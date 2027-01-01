#!/usr/bin/env bash
# test-make.sh: make/check-parts and make/seal against scratch roots, behind the tripwire.
#
# Each case has a world folder: a scratch root the two read under (MAKE_ROOT), and what the
# stand-ins answer from. Stand-ins answer for stat (a path's owner and filesystem), rpm,
# systemctl, sshd and ssh-keygen. A run "as root" puts a stand-in id first, which answers
# 0 for id -u. A guard folder stands behind the stand-ins, and the suite's tripwire behind
# both, so a call that slips past a stand-in fails and is logged.
#
# The survey's own image reader, copied in tests/fixtures/weaver-survey from WeaverTools,
# reads what seal writes.
set -uo pipefail
ROOT=$(dirname -- "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")")
TRIP=${TRIPWIRE:?set TRIPWIRE to the folder whose bin holds the tripwire}
[ -x "$TRIP/bin/sudo" ] || { echo "no tripwire at $TRIP/bin" >&2; exit 2; }
# Its cases of folders an account cannot write need an account that mode stops, so not root.
[ "$(id -u)" != 0 ] || { echo "test-make.sh runs as an account, not as root: its unwritable-folder cases need an account that a folder's mode stops." >&2; exit 2; }
MAKE=${MAKE_DIR:-$ROOT/make}
# The policy's list of labels, from the deploy folder this kit stands in, found upward, so a
# copy under runs/ reads the same one. Without it no complete root could be laid, and every
# row that names I13 or a whole root would fail for that alone.
POLICY=$ROOT
until [ -f "$POLICY/selinux/weaver.fc" ] || [ "$POLICY" = / ]; do POLICY=$(dirname -- "$POLICY"); done
[ -f "$POLICY/selinux/weaver.fc" ] || { echo "no selinux/weaver.fc above $ROOT" >&2; exit 2; }
mkdir -p "$ROOT/runs" && S=$(mktemp -d "$ROOT/runs/test-make-XXXXXX") && [ -n "$S" ] || { echo "no scratch folder under $ROOT/runs" >&2; exit 2; }
cleanup() { [ "${KEEP:-0}" = 1 ] || { chmod -R u+rwX -- "$S" 2>/dev/null; rm -rf -- "$S"; }; }
trap cleanup EXIT
# The scripts run from a staged kit, as finish-copy's run folder holds them: make/'s files,
# and in program-check/ a stand-in of the kit's program check, which A4 runs. It logs each
# run, and fails with words of its own where the world's program-check-fails stands. The
# image's own copy, laid in each root, marks the world where it is ever run.
# The walk sits beside it, as in the run folder, since check-parts reads the walk's files.
K=$S/kit/make; mkdir -p "$K/program-check"; cp -p -- "$MAKE"/* "$K/"; cp -rp -- "$(dirname -- "$MAKE")/walk" "$S/kit/walk"; MAKE=$K
cat >"$K/program-check/program_check.py" <<'PY'
import os, sys
w = os.environ.get("MAKE_WORLD", "/nonexistent")
with open(os.path.join(w, "calls"), "a") as f:
    f.write("kit program check\n")
if os.path.exists(os.path.join(w, "program-check-fails")):
    print("decommission.sh:1160: pacman is not on this machine")
    sys.exit(1)
PY
# Stand-ins for the connectors' three units as the install lays them.
WEB_UNITS=$S/web-units
mkdir -p "$WEB_UNITS"
printf '[Service]\nUser=weaver-admincon\nGroup=weaver-admincon\nExecStart=/opt/weaver-web/bin/admin-con --config /etc/weaver-web/connectors/%%i/admin/admin-con.toml\n' >"$WEB_UNITS/weaver-web-admin-con@.service"
printf '[Path]\nPathExists=/etc/weaver/%%i/gate/gate-con.toml\nUnit=weaver-web-gate-con@%%i.service\n' >"$WEB_UNITS/weaver-web-gate-con@.path"
printf '[Service]\nUser=weaver-gatecon\nExecStart=/opt/weaver-web/bin/gate-con --config /etc/weaver/%%i/gate/gate-con.toml\n' >"$WEB_UNITS/weaver-web-gate-con@.service"
trap 'exit 143' TERM; trap 'exit 130' INT
trips() { local n; n=$(grep -c TRIP "$TRIP/calls.log" 2>/dev/null); printf '%s' "${n:-0}"; }
TRIPS_BEFORE=$(trips)
FAILS=0 N=0
ok() { N=$((N + 1)); printf 'ok    %s\n' "$*"; }
bad() { N=$((N + 1)); FAILS=$((FAILS + 1)); printf 'FAIL  %s\n' "$*"; }

# ---------------------------------------------------------------- stand-ins
B=$S/bin A=$S/asroot G=$S/guard; mkdir -p "$B" "$A" "$G" "$S/out"
for n in stat rpm systemctl journalctl auditctl sshd ssh-keygen nmcli getenforce passwd chage nft restorecon modinfo nvidia-smi mokutil ss \
         loginctl pgrep useradd userdel usermod chpasswd dnf systemd-run visudo; do
    cat >"$G/$n" <<EOF
#!/bin/bash
echo "GUARD \$(basename "\$0") \$*" >>"$S/guard.log"; echo "guard: \$(basename "\$0") has no stand-in" >&2; exit 97
EOF
done
cat >"$B/ss" <<'EOF'
#!/bin/bash
# stand-in ss: the world's listening file, where it stands, as ss -H -lnut prints it
echo "ss $*" >>"$MAKE_WORLD/calls"
[ -f "$MAKE_WORLD/listening" ] && cat "$MAKE_WORLD/listening"
exit 0
EOF
cat >"$B/stat" <<'EOF'
#!/bin/bash
# stand-in stat: the owner the world names for a path, else root's, and the filesystem the
# world names for it, else one for every path. Any other format is the real stat's.
# Where the world says the machine runs, its root and / are one folder.
case "$1 $2" in
"-c %u") f=owners d=0 ;;
"-c %d") f=devices d=2049 ;;
"-c %C %n")
    # Each name with the label the world gives it, else the one of its place.
    shift 2; [ "${1:-}" != -- ] || shift
    printf '%s\n' "$@" | awk -v w="$MAKE_WORLD/labels" 'BEGIN { while ((getline l < w) > 0) { split(l, f, " "); t[f[1]] = f[2] } }
        { c = ($0 in t) ? t[$0] : ($0 ~ /\/etc\/weaver(\/|$)/ ? "weaver_conf_t" : "lib_t"); print (c == "?" ? c : "system_u:object_r:" c ":s0") " " $0 }'
    exit 0 ;;
"-c %d:%i")
    p=${@: -1}
    if [ -e "$MAKE_WORLD/running" ] && { [ "$p" = / ] || [ "${p%/}" = "${MAKE_ROOT%/}" ]; }; then echo 1:2; exit 0; fi
    exec /usr/bin/stat "$@" ;;
*) exec /usr/bin/stat "$@" ;;
esac
p=${@: -1}; p=${p%/}; [ -n "$p" ] || p=/
u=$(awk -v p="$p" '$1 == p { print $2 }' "$MAKE_WORLD/$f" 2>/dev/null)
[ -e "$p" ] || exit 1
echo "${u:-$d}"
EOF
cat >"$B/rpm" <<'EOF'
#!/bin/bash
# stand-in rpm --root=R -q --quiet -- PKG, and rpm --root=R -qa: the world's package list.
# rpm --root=R -V -- PKG: the world's rpm-verify lines, and exit 1 where it stands; where
# the world's rpm-verify-fails stands, rpm's words for a database it cannot open, exit 2.
# rpm --root=R -V -f -- FILE: rpm's words for a file no package owns where the world's
# rpm-unowned names it, else the world's rpm-verify lines for FILE, each exit 1, and exit
# 0 where none; where the world's rpm-verifyf-fails stands, a database it cannot open.
# On a root with no database it makes a new and empty one, under which nothing is
# installed, as rpm 6.1.0 does (measured on 2026-11-27).
echo "rpm $*" >>"$MAKE_WORLD/calls"
r=; for a in "$@"; do case $a in --root=*) r=${a#--root=}; r=${r%/} ;; esac; done
db=$r/usr/lib/sysimage/rpm/rpmdb.sqlite
if [ ! -f "$db" ]; then mkdir -p -- "${db%/*}" && : >"$db"; case " $* " in *" -qa "*) exit 0 ;; *) exit 1 ;; esac; fi
case " $* " in
*" -qa "*) cat "$MAKE_WORLD/packages" 2>/dev/null; exit 0 ;;
*" -V -f "*)
    f=${@: -1}
    [ ! -f "$MAKE_WORLD/rpm-verifyf-fails" ] || { echo "error: cannot open Packages database in /var/lib/rpm" >&2; exit 2; }
    if grep -qxF -- "$f" "$MAKE_WORLD/rpm-unowned" 2>/dev/null; then echo "file $f is not owned by any package"; exit 1; fi
    l=$(awk -v f="$f" '$NF == f' "$MAKE_WORLD/rpm-verify" 2>/dev/null)
    [ -n "$l" ] || exit 0; printf '%s\n' "$l"; exit 1 ;;
*" -V "*)
    [ ! -f "$MAKE_WORLD/rpm-verify-fails" ] || { echo "error: cannot open Packages database in /var/lib/rpm" >&2; exit 2; }
    [ -f "$MAKE_WORLD/rpm-verify" ] || exit 0; cat "$MAKE_WORLD/rpm-verify"; exit 1 ;;
*" -q "*) grep -qx -- "${@: -1}" "$MAKE_WORLD/packages" 2>/dev/null ;;
*) exit 97 ;;
esac
EOF
cat >"$B/systemctl" <<'EOF'
#!/bin/bash
# stand-in systemctl. --root=R is-enabled -- UNIT: the world's unit states, else not-found.
# --root=R disable -- UNIT: the world's unit reads disabled after.
# stop systemd-random-seed.service: it saves a seed as it stops, as the real one does. The
# world's seed-stop-fails makes it fail, in the stand-in's words, and it saves nothing then.
# stop NetworkManager.service and stop chronyd.service: where the world says each runs, it
# writes its state as it stops, as the real ones do. is-active: the world's chronyd.
# stop '*.timer': every timer stops, so none writes its stamp at the power-off.
# is-active weaver-finish.service: the world's state of the job's unit, else inactive.
# is-active -- weaver-admin.socket or .service: active, unless the world's inactive file
# names the unit, as a running machine whose install started them reads.
# poweroff: what a real power-off writes under the root, where nothing stopped it: a seed
# where the seed's service still runs, journal lines where journald still writes to
# /var, audit lines where auditd runs, and a wtmp record where wtmp stands.
echo "systemctl $*" >>"$MAKE_WORLD/calls"
R=${MAKE_ROOT%/}
case " $* " in
*" is-enabled "*)
    case " $* " in *" --root="*) ;; *) exit 97 ;; esac
    s=$(awk -v u="${@: -1}" '$1 == u { print $2 }' "$MAKE_WORLD/units" 2>/dev/null)
    echo "${s:-not-found}"; [ "${s:-}" = enabled ] ;;
*" disable -- "*)
    case " $* " in *" --root="*) ;; *) exit 97 ;; esac
    [ ! -e "$MAKE_WORLD/disable-fails" ] || { echo "Failed to disable unit: Access denied" >&2; exit 1; }
    u=${@: -1}; sed -i "s/^$u .*/$u disabled/" "$MAKE_WORLD/units"
    echo "Removed '/etc/systemd/system/multi-user.target.wants/$u'." >&2 ;;
" stop systemd-random-seed.service ")
    [ ! -e "$MAKE_WORLD/seed-stop-fails" ] || { echo "Job for systemd-random-seed.service canceled." >&2; exit 1; }
    mkdir -p "$R/var/lib/systemd"; echo seed >"$R/var/lib/systemd/random-seed"; touch "$MAKE_WORLD/seed-stopped" ;;
" stop NetworkManager.service ")
    [ ! -e "$MAKE_WORLD/nm-stop-fails" ] || { echo "Job for NetworkManager.service canceled." >&2; exit 1; }
    if [ -e "$MAKE_WORLD/nm-active" ]; then echo state >"$R/var/lib/NetworkManager/NetworkManager.state"; rm -f "$MAKE_WORLD/nm-active"; fi ;;
" stop chronyd.service ")
    [ ! -e "$MAKE_WORLD/chronyd-stop-fails" ] || { echo "Job for chronyd.service canceled." >&2; exit 1; }
    if [ -e "$MAKE_WORLD/chronyd-active" ]; then mkdir -p "$R/var/lib/chrony"; echo 1.0 >"$R/var/lib/chrony/drift"; rm -f "$MAKE_WORLD/chronyd-active"; fi ;;
" --quiet is-active chronyd.service ") [ -e "$MAKE_WORLD/chronyd-active" ] ;;
" stop *.timer ")
    [ ! -e "$MAKE_WORLD/timers-stop-fails" ] || { echo "Failed to stop logrotate.timer: Transaction is destructive." >&2; exit 1; }
    rm -f "$MAKE_WORLD/timers-armed" ;;
" is-active weaver-finish.service ")
    st=$(cat "$MAKE_WORLD/finish-unit" 2>/dev/null); echo "${st:-inactive}"; [ "${st:-inactive}" = active ] ;;
" is-active -- weaver-admin.socket " | " is-active -- weaver-admin.service ")
    if grep -qx -- "${@: -1}" "$MAKE_WORLD/inactive" 2>/dev/null; then echo inactive; exit 3; fi
    echo active ;;
" poweroff ")
    [ ! -e "$MAKE_WORLD/nm-active" ] || echo state >"$R/var/lib/NetworkManager/NetworkManager.state"
    [ ! -e "$MAKE_WORLD/chronyd-active" ] || { mkdir -p "$R/var/lib/chrony"; echo 1.0 >"$R/var/lib/chrony/drift"; }
    [ -e "$MAKE_WORLD/seed-stopped" ] || echo seed >"$R/var/lib/systemd/random-seed"
    [ -e "$MAKE_WORLD/journal-relinquished" ] || { mkdir -p "$R/var/log/journal/m"; echo records >>"$R/var/log/journal/m/system.journal"; }
    [ -e "$MAKE_WORLD/audit-stopped" ] || { mkdir -p "$R/var/log/audit"; echo records >>"$R/var/log/audit/audit.log"; }
    [ ! -e "$R/var/log/wtmp" ] || echo shutdown >>"$R/var/log/wtmp"
    touch "$MAKE_WORLD/powered-off" ;;
*) exit 97 ;;
esac
EOF
cat >"$B/journalctl" <<'EOF'
#!/bin/bash
# stand-in journalctl: --rotate starts a new journal file, which holds lines, and
# --relinquish-var moves journald to /run. Where the world's timers are armed, a timer fires
# as finish rotates, after the cut took the stamps, and writes its stamp. The world's
# relinquish-fails makes --relinquish-var fail, in the stand-in's words. Its log-held makes
# --rotate lay a folder under /var/log that the tests' account cannot read, after
# check-parts has read the machine.
echo "journalctl $*" >>"$MAKE_WORLD/calls"
R=${MAKE_ROOT%/}
case " $* " in
*" --rotate "*)
    [ ! -e "$MAKE_WORLD/log-held" ] || { mkdir -p "$R/var/log/held"; chmod 000 "$R/var/log/held"; }
    [ ! -e "$MAKE_WORLD/timers-armed" ] || { mkdir -p "$R/var/lib/systemd/timers"; : >"$R/var/lib/systemd/timers/stamp-logrotate.timer"; }
    [ -e "$MAKE_WORLD/journal-relinquished" ] || { mkdir -p "$R/var/log/journal/m"; echo records >"$R/var/log/journal/m/system.journal"; } ;;
*" --vacuum-time="*) ;;
*" --relinquish-var "*)
    [ ! -e "$MAKE_WORLD/relinquish-fails" ] || { echo "Failed to relinquish /var: Connection timed out" >&2; exit 1; }
    touch "$MAKE_WORLD/journal-relinquished" ;;
*) exit 97 ;;
esac
EOF
cat >"$B/auditctl" <<'EOF'
#!/bin/bash
# stand-in auditctl --signal stop: auditd stops
echo "auditctl $*" >>"$MAKE_WORLD/calls"
[ "$*" = "--signal stop" ] || exit 97
# A world file auditctl-fails makes it fail with words of its own (the stand-in's, not
# auditctl's, which are not measured).
[ ! -e "$MAKE_WORLD/auditctl-fails" ] || { echo "Error sending stop signal to auditd: Permission denied" >&2; exit 1; }
touch "$MAKE_WORLD/audit-stopped"
EOF
cat >"$B/ssh-keygen" <<'EOF'
#!/bin/bash
# stand-in ssh-keygen ... -f FILE: a throwaway key and its public half
echo "ssh-keygen $*" >>"$MAKE_WORLD/calls"
while [ $# -gt 0 ]; do [ "$1" = -f ] && f=$2; shift; done
# A world file ssh-keygen-fails makes it refuse with its own words, as it does where it
# may not write the key.
[ ! -e "$MAKE_WORLD/ssh-keygen-fails" ] || { echo "Saving key \"$f\" failed: Permission denied" >&2; exit 1; }
[ -n "${f:-}" ] && echo key >"$f" && echo key >"$f.pub"
EOF
cat >"$B/sshd" <<'EOF'
#!/bin/bash
# stand-in sshd -T ...: the settings the world names, as sshd -T prints them
echo "sshd $*" >>"$MAKE_WORLD/calls"
case " $* " in *" -T "*) ;; *) exit 97 ;; esac
# World files sshd-fails and sshd-fails.NAME make it refuse with its own words, for every
# user or for NAME, as it does where it may not read the key. sshd-silent makes it fail
# with no words.
k=; for a in "$@"; do case $a in HostKey=*) k=${a#HostKey=} ;; esac; done
[ ! -e "$MAKE_WORLD/sshd-silent" ] || exit 255
[ ! -e "$MAKE_WORLD/sshd-fails" ] || { echo "Unable to load host key: $k: Permission denied" >&2; exit 255; }
for a in "$@"; do case $a in HostKey=*) [ -f "${a#HostKey=}" ] || { echo "no hostkeys available" >&2; exit 1; } ;; esac; done
# -C user=NAME reads the world's sshd-T.NAME where it stands, as a Match block would
u=; for a in "$@"; do case $a in user=*) u=${a#user=}; u=${u%%,*} ;; esac; done
[ -z "$u" ] || [ ! -e "$MAKE_WORLD/sshd-fails.$u" ] || { echo "Unable to load host key: $k: Permission denied" >&2; exit 255; }
# A world file sshd-reads makes it read the settings file -f names instead, as sshd does:
# each Include's files in lexical order, a Match block ending with its file, the first
# value of a keyword winning, a matched block's over the global ones. A path outside
# MAKE_SCRATCH is the machine reading's own, read from the world's host folder.
if [ -e "$MAKE_WORLD/sshd-reads" ]; then
    f=; prev=; for a in "$@"; do [ "$prev" = -f ] && f=$a; prev=$a; done
    exec /usr/bin/python3 -I - "$f" "$u" "$MAKE_SCRATCH" "$MAKE_WORLD/host" <<'PY'
import glob, re, shlex, sys
top, user, scratch, host = sys.argv[1:]
inside = scratch.rstrip("/") + "/"
def actual(p):
    return p if p.startswith(inside) else host + p
def machine(hit):
    return hit if hit.startswith(inside) else hit[len(host):]
found = {"global": {}, "match": {}}
def read(path, state, depth):
    if depth > 16:
        sys.exit("too many recursive configuration includes")
    try:
        text = open(actual(path)).read()
    except OSError as e:
        sys.exit("%s: %s" % (path, e.strerror))
    for line in text.split("\n"):
        line = line.split("#")[0]
        m = re.match(r"\s*([A-Za-z]+)(?:\s*=\s*|\s+)(.+)$", line)
        if not m:
            continue
        key, val = m.group(1).lower(), m.group(2).strip()
        if key == "include":
            saved = dict(state)
            for pat in shlex.split(val):
                if not pat.startswith("/"):
                    pat = "/etc/ssh/" + pat
                for hit in sorted(glob.glob(actual(pat))):
                    read(machine(hit), state, depth + 1)
            state.update(saved)
        elif key == "match":
            w = val.split()
            state["in"] = w != ["all"]
            state["on"] = len(w) == 2 and w[0].lower() == "user" and w[1] == user
        elif not state["in"]:
            found["global"].setdefault(key, val)
        elif state["on"]:
            found["match"].setdefault(key, val)
read(top, {"in": False, "on": False}, 0)
out = {"passwordauthentication": "yes", "kbdinteractiveauthentication": "yes", "permitemptypasswords": "no",
       "permitrootlogin": "prohibit-password", "authorizedkeysfile": ".ssh/authorized_keys .ssh/authorized_keys2",
       "authorizedkeyscommand": "none", "port": "22"}
out.update(found["global"])
out.update(found["match"])
for k, v in out.items():
    print("%s %s" % (k, v))
PY
fi
if [ -n "$u" ] && [ -f "$MAKE_WORLD/sshd-T.$u" ]; then cat "$MAKE_WORLD/sshd-T.$u"; else cat "$MAKE_WORLD/sshd-T"; fi
EOF
# The accounts' stand-ins act on the root's passwd, shadow and group, as the real ones act
# on the machine's, and first write each account file's backup, FILE-, as the real ones do.
# A world file NAME-fails makes NAME fail with its own words.
cat >"$B/useradd" <<'EOF'
#!/bin/bash
# stand-in useradd --create-home --groups G --comment C NAME
echo "useradd $*" >>"$MAKE_WORLD/calls"
[ ! -e "$MAKE_WORLD/useradd-fails" ] || { echo "useradd: cannot lock /etc/passwd; try again later." >&2; exit 1; }
R=${MAKE_ROOT%/}; n=${@: -1}; c= g=
for f in passwd shadow group gshadow subuid subgid; do [ ! -f "$R/etc/$f" ] || cp -p "$R/etc/$f" "$R/etc/$f-"; done
while [ $# -gt 1 ]; do case $1 in --comment) c=$2; shift ;; --groups) g=$2; shift ;; esac; shift; done
uid=1000; while awk -F: -v u="$uid" '$3 == u { f = 1 } END { exit !f }' "$R/etc/passwd"; do uid=$((uid + 1)); done
echo "$n:x:$uid:$uid:$c:/home/$n:/bin/bash" >>"$R/etc/passwd"; echo "$n:x:$uid:" >>"$R/etc/group"; echo "$n:!!:20418:0:99999:7:::" >>"$R/etc/shadow"
for x in ${g//,/ }; do
    awk -F: -v OFS=: -v x="$x" -v n="$n" '$1 == x { $4 = ($4 == "" ? n : $4 "," n) } 1' "$R/etc/group" >"$R/etc/group.new" && mv "$R/etc/group.new" "$R/etc/group"
done
mkdir -p "$R/home/$n"; echo "$R/home/$n $uid" >>"$MAKE_WORLD/owners"
# A world file at-useradd: run in the world's folder once the home is made.
[ ! -f "$MAKE_WORLD/at-useradd" ] || (cd "$MAKE_WORLD" && bash at-useradd)
# A world file useradd-partway: the account is written, and useradd fails after it.
[ ! -e "$MAKE_WORLD/useradd-partway" ] || { echo "useradd: cannot set SELinux context for home directory /home/$n" >&2; exit 12; }
EOF
cat >"$B/userdel" <<'EOF'
#!/bin/bash
# stand-in userdel [-r] NAME: -r takes the home and the mail spool
echo "userdel $*" >>"$MAKE_WORLD/calls"
[ ! -e "$MAKE_WORLD/userdel-fails" ] || { echo "userdel: user ${@: -1} is currently used by process 4242" >&2; exit 8; }
R=${MAKE_ROOT%/}; n=${@: -1}
home=$(awk -F: -v n="$n" '$1 == n { print $6 }' "$R/etc/passwd")
[ -n "$home" ] || { echo "userdel: user '$n' does not exist" >&2; exit 6; }
for f in passwd shadow group gshadow subuid subgid; do [ ! -f "$R/etc/$f" ] || cp -p "$R/etc/$f" "$R/etc/$f-"; done
for f in passwd shadow; do awk -F: -v n="$n" '$1 != n' "$R/etc/$f" >"$R/etc/$f.new" && mv "$R/etc/$f.new" "$R/etc/$f"; done
awk -F: -v OFS=: -v n="$n" '$1 == n { next } { k = split($4, m, ","); v = ""; for (i = 1; i <= k; i++) if (m[i] != n) v = v (v == "" ? "" : ",") m[i]; $4 = v } 1' \
    "$R/etc/group" >"$R/etc/group.new" && mv "$R/etc/group.new" "$R/etc/group"
# A world file userdel-partway: the account files are written, and userdel fails after them.
[ ! -e "$MAKE_WORLD/userdel-partway" ] || { echo "userdel: cannot remove entry '$n' from /etc/subuid" >&2; exit 10; }
case " $* " in
*" -r "*)
    rm -rf -- "$R$home"; rm -f -- "$R/var/spool/mail/$n"
    # the home is gone, so the world names no owner for it
    awk -v p="$R$home" '$1 != p' "$MAKE_WORLD/owners" >"$MAKE_WORLD/owners.new" && mv "$MAKE_WORLD/owners.new" "$MAKE_WORLD/owners" ;;
esac
EOF
cat >"$B/visudo" <<'EOF'
#!/bin/bash
# stand-in visudo -cf FILE: sudo's reading of one rule file, as visudo 1.9 says it. A
# world file visudo-fails makes it refuse every file, and visudo-fails-late a file whose
# name ends in .new alone, in sudo's words.
echo "visudo $*" >>"$MAKE_WORLD/calls"
[ "$#" = 2 ] && [ "$1" = -cf ] || exit 97
[ -f "$2" ] || { echo "visudo: unable to open $2: No such file or directory" >&2; exit 1; }
if [ -e "$MAKE_WORLD/visudo-fails" ] || { [ -e "$MAKE_WORLD/visudo-fails-late" ] && [ "${2%.new}" != "$2" ]; }; then
    echo ">>> $2: syntax error near line 1 <<<" >&2; echo "parse error in $2 near line 1"; exit 1
fi
echo "$2: parsed OK"
EOF
cat >"$B/chpasswd" <<'EOF'
#!/bin/bash
# stand-in chpasswd: NAME:PASSWORD on standard input sets NAME's hash
echo "chpasswd $*" >>"$MAKE_WORLD/calls"
[ ! -e "$MAKE_WORLD/chpasswd-fails" ] || { echo "chpasswd: cannot open /etc/shadow" >&2; exit 1; }
R=${MAKE_ROOT%/}; IFS=: read -r n _
awk -F: -v OFS=: -v n="$n" '$1 == n { $2 = "$6$stand-in$hash" } 1' "$R/etc/shadow" >"$R/etc/shadow.new" && mv "$R/etc/shadow.new" "$R/etc/shadow"
# The real one sets a short password, says so and exits 0 (measured on the first copy,
# 2026-11-27), so the job reads its status alone.
echo "BAD PASSWORD: The password is shorter than 8 characters" >&2
EOF
cat >"$B/chage" <<'EOF'
#!/bin/bash
# stand-in chage --lastday 0 NAME
echo "chage $*" >>"$MAKE_WORLD/calls"
[ ! -e "$MAKE_WORLD/chage-fails" ] || { echo "chage: cannot lock /etc/shadow; try again later." >&2; exit 1; }
[ "$1 $2" = "--lastday 0" ] || exit 97
R=${MAKE_ROOT%/}
awk -F: -v OFS=: -v n="$3" '$1 == n { $3 = 0 } 1' "$R/etc/shadow" >"$R/etc/shadow.new" && mv "$R/etc/shadow.new" "$R/etc/shadow"
EOF
cat >"$B/usermod" <<'EOF'
#!/bin/bash
# stand-in usermod --password HASH NAME
echo "usermod $*" >>"$MAKE_WORLD/calls"
[ ! -e "$MAKE_WORLD/usermod-fails" ] || { echo "usermod: cannot lock /etc/shadow; try again later." >&2; exit 1; }
[ "$1" = --password ] || exit 97
R=${MAKE_ROOT%/}
awk -F: -v OFS=: -v n="$3" -v h="$2" '$1 == n { $2 = h } 1' "$R/etc/shadow" >"$R/etc/shadow.new" && mv "$R/etc/shadow.new" "$R/etc/shadow"
EOF
cat >"$B/loginctl" <<'EOF'
#!/bin/bash
# stand-in loginctl show-user NAME --property=Sessions --value: two sessions, as systemd 262
# lists for one SSH login (one of class user, one of class manager). The world's file holds
# the polls each has left, each call taking one off each that stands, then the real words
# for no session. terminate-user NAME: recorded, and the world's at-terminate run in the
# world's folder, as what the account did before its last session ended.
echo "loginctl $*" >>"$MAKE_WORLD/calls"
case $1 in
show-user)
    read -r a b <"$MAKE_WORLD/sessions" 2>/dev/null; a=${a:-0} b=${b:-0} l=
    if [ "$a" -gt 0 ] || [ "$b" -gt 0 ]; then
        if [ "$a" -gt 0 ]; then l=c1; a=$((a - 1)); fi
        if [ "$b" -gt 0 ]; then l="${l:+$l }c2"; b=$((b - 1)); fi
        echo "$a $b" >"$MAKE_WORLD/sessions"; echo "$l"; exit 0
    fi
    echo "Failed to get user: User ID 1000 is not logged in or lingering" >&2; exit 1 ;;
terminate-user) [ ! -f "$MAKE_WORLD/at-terminate" ] || (cd "$MAKE_WORLD" && bash at-terminate); exit 0 ;;
*) exit 97 ;;
esac
EOF
cat >"$B/pgrep" <<'EOF'
#!/bin/bash
# stand-in pgrep -u UID: a process while the world's count stands above 0, as loginctl
echo "pgrep $*" >>"$MAKE_WORLD/calls"
n=$(cat "$MAKE_WORLD/procs" 2>/dev/null); n=${n:-0}
if [ "$n" -gt 0 ]; then echo $((n - 1)) >"$MAKE_WORLD/procs"; echo 4242; exit 0; fi
exit 1
EOF
cat >"$B/timeout" <<'EOF'
#!/bin/bash
# stand-in timeout [--kill-after=N] SECONDS COMMAND...: runs COMMAND, or answers 124 at
# once, as a command that ran past SECONDS, where a line of the world file hangs names
# COMMAND whole, and 137, as one killed N seconds after it did not end at the TERM, where a
# line of the world file killed names it
echo "timeout $*" >>"$MAKE_WORLD/calls"
k=0; case $1 in --kill-after=*) k=1; shift ;; esac
shift
grep -qxF -- "$*" "$MAKE_WORLD/hangs" 2>/dev/null && exit 124
[ "$k" = 1 ] && grep -qxF -- "$*" "$MAKE_WORLD/killed" 2>/dev/null && exit 137
exec "$@"
EOF
cat >"$B/dnf" <<'EOF'
#!/bin/bash
# stand-in dnf clean all: the package caches emptied
echo "dnf $*" >>"$MAKE_WORLD/calls"
[ ! -e "$MAKE_WORLD/dnf-fails" ] || { echo "Failed to clean cache: Permission denied" >&2; exit 1; }
[ "$*" = "clean all" ] || exit 97
R=${MAKE_ROOT%/}; find "$R/var/cache/libdnf5" "$R/var/cache/dnf" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + 2>/dev/null; exit 0
EOF
cat >"$B/systemd-run" <<'EOF'
#!/bin/bash
# stand-in systemd-run: recorded, and started. A --wait unit runs its command here and
# answers its status, as the real one does: with no environment but the -E settings, PATH
# (where the stand-ins are) and MAKE_WORLD, the tests' own. The real unit's PATH is
# systemd's, and the tests' stand-ins stand in for the programs on it.
# - A world file unit-denies-keygen models SELinux's targeted policy in a unit started
#   from a root shell, measured on the first copy on 2026-11-27: ssh-keygen may not write
#   its throwaway key under /run unless the unit is given the context unconfined_service_t.
# - unit-denies-keygen-always denies it whatever the context, as a refusal seen in a unit
#   alone, so a reading not made in a unit reads ok.
echo "systemd-run $*" >>"$MAKE_WORLD/calls"
# systemd-run-fails fails the job's unit, and systemd-run-read-fails the reading's.
case " $* " in
*" --unit=weaver-finish "*) [ ! -e "$MAKE_WORLD/systemd-run-fails" ] || { echo "Failed to start transient service unit: Unit weaver-finish.service was already loaded or has a fragment file." >&2; exit 1; } ;;
*" --unit=weaver-finish-read "*) [ ! -e "$MAKE_WORLD/systemd-run-read-fails" ] || { echo "Failed to start transient service unit: Unit weaver-finish-read.service was already loaded or has a fragment file." >&2; exit 1; } ;;
esac
wait=0 ctx= envs=() prev=
while [ $# -gt 0 ] && [ "$1" != -- ]; do
    case $1 in
    --wait) wait=1 ;;
    -E) envs+=("$2"); shift ;;
    -p) case $2 in SELinuxContext=*) ctx=${2#SELinuxContext=} ;; esac; shift ;;
    esac
    shift
done
[ "${1:-}" = -- ] && shift
[ "$wait" = 1 ] || exit 0
p=$PATH
if [ -e "$MAKE_WORLD/unit-denies-keygen-always" ] || { [ -e "$MAKE_WORLD/unit-denies-keygen" ] && [ "$ctx" != system_u:system_r:unconfined_service_t:s0 ]; }; then
    mkdir -p "$MAKE_WORLD/unit-bin"
    printf '#!/bin/bash\nf=; while [ $# -gt 0 ]; do [ "$1" = -f ] && f=$2; shift; done\necho "Saving key \\"$f\\" failed: Permission denied" >&2\nexit 1\n' >"$MAKE_WORLD/unit-bin/ssh-keygen"
    chmod 0755 "$MAKE_WORLD/unit-bin/ssh-keygen"
    p=$MAKE_WORLD/unit-bin:$PATH
fi
env -i PATH="$p" MAKE_WORLD="$MAKE_WORLD" "${envs[@]}" "$@"
EOF
cat >"$B/sleep" <<'EOF'
#!/bin/bash
exit 0
EOF
cat >"$A/id" <<'EOF'
#!/bin/bash
[ "$*" = -u ] && { echo 0; exit 0; }
exec /usr/bin/id "$@"
EOF
chmod 0755 "$B"/* "$A"/* "$G"/*
P_USER=$B:$G:$TRIP/bin:/usr/bin
P_ROOT=$A:$P_USER
# path_without WHO NAMES...: a PATH of one folder that finds what WHO's PATH finds, with
# NAMES on no folder of it, as on a machine that reads the disk and lacks those programs.
# A runner given it in DROP_PATH uses it in place of its own.
path_without() {
    local who=$1 p d f dirs; shift
    p=$S/pathless-$who-$(tr ' ' '-' <<<"$*"); rm -rf -- "$p"; mkdir -p "$p"
    dirs=(/usr/bin "$TRIP/bin" "$G" "$B"); [ "$who" = root ] && dirs+=("$A")
    for d in "${dirs[@]}"; do for f in "$d"/*; do [ -x "$f" ] && ln -sfn -- "$f" "$p/${f##*/}"; done; done
    for f in "$@"; do rm -f -- "$p/$f"; done
    echo "$p"
}

# ---------------------------------------------------------------- the complete root
WALK_PROGS=$(sed -n 's/^PROGRAMS="\(awk .*wipefs\)"$/\1/p' "$ROOT/walk/weaver-setup")
I7_UNITS="dnf-makecache.timer unbound-anchor.timer systemd-sysext.service systemd-homed.service systemd-userdbd.socket"
# complete NAME: a root that holds every part the list asks for, and nothing list 2 removes
complete() {
    local w=$S/w/$1 r p
    r=$w/root; rm -rf -- "$w"; mkdir -p "$r" "$w/run"
    mkdir -p "$r"/usr/bin "$r"/usr/local/sbin "$r"/usr/local/bin "$r"/etc "$r"/boot/grub2 "$r"/opt "$r"/root "$r"/home \
        "$r"/tmp "$r"/var/tmp "$r"/var/log "$r"/var/lib/systemd "$r"/var/lib/NetworkManager "$r"/var/cache/libdnf5 \
        "$r"/etc/sudoers.d "$r"/etc/ssh "$r"/etc/NetworkManager/system-connections "$r"/etc/NetworkManager/conf.d "$r"/mnt
    ln -s bin "$r/usr/sbin"
    mkdir -p "$r/usr/lib/sysimage/rpm"; echo rpmdb >"$r/usr/lib/sysimage/rpm/rpmdb.sqlite"
    # shellcheck disable=SC2086
    for p in $WALK_PROGS mokutil realpath dirname python3 systemd-detect-virt modinfo ldconfig findmnt setquota quotaon nologin nmtui; do
        printf '#!/bin/sh\nexit 0\n' >"$r/usr/bin/$p"; chmod 0755 "$r/usr/bin/$p"
    done
    mkdir -p "$r/usr/lib64"; printf '\177ELF\2\1' >"$r/usr/lib64/libgomp.so.1.0.0"; ln -s libgomp.so.1.0.0 "$r/usr/lib64/libgomp.so.1"
    printf 'NAME="Fedora Linux"\nVERSION_ID=45\nVARIANT_ID=cloud\n' >"$r/etc/os-release"
    printf '/bin/sh\n/bin/bash\n/usr/bin/bash\n' >"$r/etc/shells"
    printf 'sudo\ncoreutils\nrootfiles\n' >"$w/packages"
    # part C, as install-carry.sh lays it
    mkdir -p "$r/opt/weaver/bin" "$r/opt/weaver/lib" "$r/opt/weaver/deploy" "$r/etc/weaver/stack" "$r/etc/weaver/admin"
    for p in worker weaver-admin weaver-gate weaver-spu weaver-state weaver-loop-launch weaver-shell-con busybox weaver-admin-service; do
        printf '#!/bin/sh\nexit 0\n' >"$r/opt/weaver/bin/$p"; chmod 0755 "$r/opt/weaver/bin/$p"
    done
    echo "sh ls" >"$r/opt/weaver/bin/busybox.applets"
    mkdir -p "$r/opt/weaver/lib/weaver-loop" "$r/opt/weaver/lib/weaver-loop-pycache" "$r/usr/lib64/python3.99"
    for p in runner.py weaver_board.py; do echo "# $p" >"$r/opt/weaver/lib/weaver-loop/$p"; done
    echo "loop interpreter" >"$r/usr/bin/python3.99"; chmod 0755 "$r/usr/bin/python3.99"
    echo "loader" >"$r/usr/lib64/loop-loader.so"; echo "library" >"$r/usr/lib64/loop-library.so"
    printf 'weaver-loop-grant 1\ninterpreter %s /usr/bin/python3.99\nexecute /usr/lib64/loop-loader.so\nread /usr/lib64/loop-library.so\nbeneath /usr/lib64/python3.99\npycache /opt/weaver/lib/weaver-loop-pycache\n' \
        "$(sha256sum <"$r/usr/bin/python3.99" | cut -c1-64)" >"$r/opt/weaver/lib/weaver-loop/grant"
    chmod 0755 "$r/opt/weaver/lib/weaver-loop" "$r/opt/weaver/lib/weaver-loop-pycache"; chmod 0644 "$r/opt/weaver/lib/weaver-loop/"*
    printf 'carry = 0000000000000000000000000000000000000000000000000000000000000000\n' >"$r/etc/weaver/stack/install-tuple"
    cat >"$r/opt/weaver/deploy/program_check.py" <<'PY'
import os
open(os.path.join(os.environ.get("MAKE_WORLD", "/nonexistent"), "image-check-ran"), "w").close()
PY
    echo "deploy/decommission.sh" >"$r/opt/weaver/deploy/deployed-copy.txt"
    # part D
    # Root's home holds the skeleton Fedora's rootfiles lays there, which 2.25 keeps.
    for p in .bash_logout .bash_profile .bashrc .cshrc .tcshrc; do echo "# $p" >"$r/root/$p"; done
    printf '%s\n' 'root:x:0:0:root:/root:/bin/bash' 'nobody:x:65534:65534:Kernel Overflow User:/:/usr/sbin/nologin' \
        'weaver-gatecon:x:981:981::/:/usr/sbin/nologin' 'weaver-admincon:x:982:982::/:/usr/sbin/nologin' \
        'weaver-pair:x:983:983::/:/usr/sbin/nologin' 'weaver-admin:x:984:984::/:/usr/sbin/nologin' >"$r/etc/passwd"
    printf '%s\n' 'root:x:0:' 'nobody:x:65534:' 'weaver-gatecon:x:981:' 'weaver-admincon:x:982:' 'weaver-pair:x:983:' 'weaver-admin:x:984:' >"$r/etc/group"
    printf 'UID_MIN                  1000\nSYS_UID_MAX               999\n' >"$r/etc/login.defs"
    # part E
    mkdir -p "$r/etc/weaver-web/pairing/gate" "$r/etc/weaver-web/pairing/admin" "$r/etc/weaver-web/pairing/exchange" \
        "$r/etc/weaver-web/connectors" "$r/opt/weaver-web/bin" "$r/opt/weaver-appliance/bin" \
        "$r/opt/weaver-appliance/libexec/weaver-setup" "$r/etc/weaver-appliance" "$r/etc/weaver-setup"
    chmod 0700 "$r/etc/weaver-web/pairing/gate" "$r/etc/weaver-web/pairing/admin"
    printf '%s 981\n%s 983\n' "$r/etc/weaver-web/pairing/gate" "$r/etc/weaver-web/pairing/exchange" >"$w/owners"
    : >"$w/devices"
    # part F
    for p in gate-con admin-con; do printf '\177ELF stand-in\n' >"$r/opt/weaver-web/bin/$p"; chmod 0755 "$r/opt/weaver-web/bin/$p"; done
    printf '#!/usr/bin/python3 -I\n' >"$r/opt/weaver-appliance/bin/weaver-survey"; chmod 0755 "$r/opt/weaver-appliance/bin/weaver-survey"
    echo "appliance.version = 6.0" >"$r/etc/weaver-appliance/stamp"; echo "stand-in" >"$r/etc/weaver-appliance/MANIFEST"
    # part G
    for p in weaver-setup read-lines.py read-disks.py read-net.py; do cp "$ROOT/walk/$p" "$r/opt/weaver-appliance/libexec/weaver-setup/$p"; done
    chmod 0755 "$r/opt/weaver-appliance/libexec/weaver-setup/weaver-setup"
    chmod 0644 "$r/opt/weaver-appliance/libexec/weaver-setup/read-lines.py" "$r/opt/weaver-appliance/libexec/weaver-setup/read-disks.py" \
        "$r/opt/weaver-appliance/libexec/weaver-setup/read-net.py"
    sed 's/^WALK_RUNNER=.*/WALK_RUNNER=root/; s/^SECOND_RUN=.*/SECOND_RUN=stop/' "$ROOT/walk/settings" >"$r/opt/weaver-appliance/libexec/weaver-setup/settings"
    ln -s /opt/weaver-appliance/libexec/weaver-setup/weaver-setup "$r/usr/local/sbin/weaver-setup"
    printf '8.6\n8.9\n12.0\n12.1\n' >"$r/etc/weaver-setup/card-capabilities"
    mkdir -p "$r/etc/profile.d"; cp "$ROOT/walk/setup-prompt.sh" "$r/etc/profile.d/weaver-setup-prompt.sh"
    # parts H and I
    printf 'Include /etc/ssh/sshd_config.d/*.conf\n' >"$r/etc/ssh/sshd_config"
    printf '%s\n' 'passwordauthentication no' 'kbdinteractiveauthentication no' 'permitemptypasswords no' \
        'permitrootlogin prohibit-password' 'authorizedkeysfile .ssh/authorized_keys' 'authorizedkeyscommand none' 'port 22' >"$w/sshd-T"
    { echo "sshd.service disabled"; echo "sshd.socket disabled"; echo "NetworkManager.service enabled"; echo "weaver-address-issue.service enabled"; echo "weaver-admin.socket enabled"; echo "weaver-admin.service enabled"; for p in $I7_UNITS; do echo "$p masked"; done; } >"$w/units"
    # SSH off at every boot (H4), Fedora's own preset after the appliance's, and no card up by
    # itself (I10), with Fedora's shipped drop-ins beside it
    mkdir -p "$r/etc/systemd/system-preset" "$r/usr/lib/systemd/system-preset" "$r/usr/lib/NetworkManager/conf.d"
    printf '%s\n' 'disable sshd.service' 'disable sshd.socket' >"$r/etc/systemd/system-preset/10-weaver-appliance.preset"
    printf '%s\n' '# Fedora' 'enable sshd.service' 'enable NetworkManager.service' >"$r/usr/lib/systemd/system-preset/90-default.preset"
    printf '%s\n' 'disable *' >"$r/usr/lib/systemd/system-preset/99-default-disable.preset"
    printf '[main]\nno-auto-default=*\n' >"$r/etc/NetworkManager/conf.d/50-weaver-appliance.conf"
    printf '[connection-wifi]\nwifi.cloned-mac-address=preserve\n' >"$r/usr/lib/NetworkManager/conf.d/22-wifi-mac-addr.conf"
    mkdir -p "$r/etc/systemd/coredump.conf.d" "$r/etc/selinux"
    printf '[Coredump]\nStorage=none\nProcessSizeMax=0\n' >"$r/etc/systemd/coredump.conf.d/50-weaver-appliance.conf"
    echo weaver-appliance >"$r/etc/hostname"
    printf '%s\n' '# Loopback entries; do not change.' '# For historical reasons, localhost precedes localhost.localdomain:' \
        '127.0.0.1   localhost localhost.localdomain localhost4 localhost4.localdomain4' \
        '::1         localhost localhost.localdomain localhost6 localhost6.localdomain6' >"$r/etc/hosts"
    echo SELINUX=enforcing >"$r/etc/selinux/config"
    # the agent's module in the store, the loaded list of labels, and each program's label
    mkdir -p "$r/var/lib/selinux/targeted/active/modules/400/weaver" "$r/etc/selinux/targeted/contexts/files"
    echo "(block weaver)" >"$r/var/lib/selinux/targeted/active/modules/400/weaver/cil"
    printf '/usr/bin/callweaver\t--\tsystem_u:object_r:callweaver_exec_t:s0\n' >"$r/etc/selinux/targeted/contexts/files/file_contexts"
    sed -nE 's/^([^#[:space:]]+)(.*)gen_context\(([^,]*),s0\)$/\1\2\3:s0/p' "$POLICY/selinux/weaver.fc" >>"$r/etc/selinux/targeted/contexts/files/file_contexts"
    awk -v r="$r" '$1 ~ /^\/opt\/weaver(-web)?\/bin\// { split($NF, f, ":"); print r $1, f[3] }' "$r/etc/selinux/targeted/contexts/files/file_contexts" >"$w/labels"
    # list 2 done
    : >"$r/etc/machine-id"; chmod 0444 "$r/etc/machine-id"
    printf '# the system\nUUID=1111 / xfs defaults 0 0\n' >"$r/etc/fstab"
    : >"$r/var/log/lastlog"
    echo "kernel stand-in" >"$r/boot/vmlinuz-stand-in"; echo "env" >"$r/boot/grub2/grubenv"
    # the starting account, as the making's step 18 makes it: in wheel, its home its own, its
    # first password expired, and root's locked. sshd reads keys alone for it, as for root.
    echo "weaver:x:1000:1000:Weaver appliance:/home/weaver:/bin/bash" >>"$r/etc/passwd"
    printf '%s\n' 'weaver:x:1000:' 'wheel:x:10:weaver' >>"$r/etc/group"
    mkdir -p "$r/home/weaver"; echo "$r/home/weaver 1000" >>"$w/owners"
    # its home holds what useradd copies from /etc/skel, which 2.25 keeps
    mkdir -p "$r/etc/skel/.config/app"; echo "# skel .bashrc" >"$r/etc/skel/.bashrc"; echo "a=1" >"$r/etc/skel/.config/app/settings"
    cp -r "$r/etc/skel/." "$r/home/weaver/"
    printf '%s\n' 'root:!:20417:0:99999:7:::' 'weaver:$6$stand-in$hash:0:0:99999:7:::' >"$r/etc/shadow"
    # its sudo rule, the one file /etc/sudoers.d holds: its sudo asks no password (2.5)
    echo 'weaver ALL=(ALL) NOPASSWD: ALL' >"$r/etc/sudoers.d/90-weaver"; chmod 0440 "$r/etc/sudoers.d/90-weaver"
    # and Fedora's /etc/sudoers, which ends in the folder's include, so sudo reads the rule
    printf '%s\n' '## Allows people in group wheel to run all commands' '%wheel  ALL=(ALL)       ALL' '' \
        '## Read drop-in files from /etc/sudoers.d (the # here does not mean a comment)' '#includedir /etc/sudoers.d' >"$r/etc/sudoers"
    mkdir -p "$r/etc/ssh/sshd_config.d"
    # auditd's settings, Fedora's but for the two
    mkdir -p "$r/etc/audit"
    printf '%s\n' 'space_left_action = SYSLOG' 'admin_space_left = 50' 'admin_space_left_action = ROTATE' 'disk_full_action = rotate' \
        'disk_error_action = SUSPEND' >"$r/etc/audit/auditd.conf"
    # the resolver's port 5355 off
    mkdir -p "$r/etc/systemd/resolved.conf.d"
    printf '[Resolve]\n#LLMNR=resolve\n' >"$r/etc/systemd/resolved.conf"
    printf '[Resolve]\nLLMNR=no\n' >"$r/etc/systemd/resolved.conf.d/50-weaver-appliance.conf"
    # the console's address lines, as NetworkManager's dispatcher script
    mkdir -p "$r/etc/NetworkManager/dispatcher.d"
    cp "$ROOT/walk/address-issue" "$r/etc/NetworkManager/dispatcher.d/50-weaver-address"
    chmod 0755 "$r/etc/NetworkManager/dispatcher.d/50-weaver-address"
    mkdir -p "$r/etc/systemd/system"
    cp "$ROOT/walk/weaver-address-issue.service" "$r/etc/systemd/system/weaver-address-issue.service"
    chmod 0644 "$r/etc/systemd/system/weaver-address-issue.service"
    for u in weaver-web-admin-con@.service weaver-web-gate-con@.path weaver-web-gate-con@.service; do
        cp "$WEB_UNITS/$u" "$r/etc/systemd/system/$u"; chmod 0644 "$r/etc/systemd/system/$u"
    done
    # the stack's record of the connectors' five files, as the install writes it
    for p in /opt/weaver-web/bin/gate-con /opt/weaver-web/bin/admin-con /etc/systemd/system/weaver-web-admin-con@.service \
        /etc/systemd/system/weaver-web-gate-con@.service /etc/systemd/system/weaver-web-gate-con@.path; do
        printf '%s %s\n' "$(sha256sum <"$r$p" | cut -c1-64)" "$p"
    done >"$r/etc/weaver/stack/connectors"
    # the weaver-admin service's units, as the carry install lays them from the set's own
    # templates, which it keeps nowhere on the machine
    printf '[Socket]\nListenStream=/run/weaver-admin.sock\n' >"$r/etc/systemd/system/weaver-admin.socket"
    printf '[Service]\nType=exec\nExecStart=/opt/weaver/bin/weaver-admin-service\nKillMode=process\n' >"$r/etc/systemd/system/weaver-admin.service"
    chmod 0644 "$r/etc/systemd/system/weaver-admin.socket" "$r/etc/systemd/system/weaver-admin.service"
    mkdir -p "$r/etc/tmpfiles.d"
    cp "$ROOT/walk/weaver-address-issue-tmpfiles.conf" "$r/etc/tmpfiles.d/weaver-address-issue.conf"
    chmod 0644 "$r/etc/tmpfiles.d/weaver-address-issue.conf"
    : >"$w/calls"
}
# run_cp WORLD CASE [root]: check-parts, its output kept, its exit status printed
run_cp() {
    local w=$S/w/$1 path=$P_USER
    [ "${3:-}" = root ] && path=$P_ROOT
    [ -z "${DROP_PATH:-}" ] || path=$DROP_PATH
    env -i HOME="$S" LANG=C.UTF-8 PATH="$path" MAKE_ROOT="$w/root" MAKE_WORLD="$w" MAKE_SCRATCH="$w/run" \
        bash "$MAKE/check-parts" >"$S/out/$2.txt" 2>&1
    echo $?
}
# run_seal WORLD CASE [root|user] ARGS...: seal, as run_cp
run_seal() {
    local w=$S/w/$1 c=$2 who=$3 path=$P_USER; shift 3
    [ "$who" = root ] && path=$P_ROOT
    [ -z "${DROP_PATH:-}" ] || path=$DROP_PATH
    env -i HOME="$S" LANG=C.UTF-8 PATH="$path" MAKE_ROOT="$w/root" MAKE_WORLD="$w" MAKE_SCRATCH="$w/run" \
        bash "${SEAL_KIT:-$MAKE}/seal" "$@" >"$S/out/$c.txt" 2>&1
    echo $?
}
# run_finish WORLD CASE [root|user] ARGS...: finish, as run_seal
run_finish() {
    local w=$S/w/$1 c=$2 who=$3 path=$P_USER; shift 3
    [ "$who" = root ] && path=$P_ROOT
    [ -z "${DROP_PATH:-}" ] || path=$DROP_PATH
    env -i HOME="$S" LANG=C.UTF-8 PATH="$path" MAKE_ROOT="$w/root" MAKE_WORLD="$w" MAKE_SCRATCH="$w/run" \
        bash "${FINISH_KIT:-$MAKE}/finish" "$@" >"$S/out/$c.txt" 2>&1
    echo $?
}
# running NAME: a complete root on a machine that runs: the world says the root is /, and
# the machine has written its seed, its logs and its temporary files
running() {
    local r
    complete "$1"; r=$S/w/$1/root; touch "$S/w/$1/running"
    echo seed >"$r/var/lib/systemd/random-seed"
    mkdir -p "$r/var/log/journal/m" "$r/var/log/audit"; echo records >"$r/var/log/journal/m/system.journal"
    echo records >"$r/var/log/audit/audit.log"; echo records >"$r/var/log/messages"; echo old >"$r/var/log/messages.1"
    echo boot >"$r/var/log/wtmp"; echo x >"$r/tmp/a"; mkdir -p "$r/var/tmp/systemd-private-x"; echo x >"$r/var/tmp/systemd-private-x/f"
}
ids() { awk '$1 ~ /^([A-I][0-9]*|2\.[0-9]+)$/ { print $1 }' "$S/out/$1.txt" | tr '\n' ' '; }
status_of() { awk -v i="$2" '$1 "" == i "" { print $2 }' "$S/out/$1.txt"; }
# all_status CASE WANT ITEM...: every ITEM reads WANT in CASE's output; 1 at the first that does not
all_status() { local c=$1 w=$2 i; shift 2; for i in "$@"; do [ "$(status_of "$c" "$i")" = "$w" ] || return 1; done; }
# listing ROOT: every path's type, mode, owner, size, link target and content digest
listing() {
    ( cd -- "$1" && find . -printf '%p %y %m %U %s %l\n' | LC_ALL=C sort
      find . -type f -readable -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum )
}

# ---------------------------------------------------------------- check-parts
ALL_IDS="A1 A2 A3 A4 A5 A6 A7 A8 B C1 C2 C3 C4 D1 D2 D3 D4 D5 E F1 F2 F3 F4 G1 G2 G3 G4 H1 H2 H3 H4 I1 I2 I3 I4 I5 I6 I7 I8 I9 I10 I11 I12 I13 2.1 2.2 2.3 2.4 2.5 2.6 2.7 2.8 2.9 2.10 2.11 2.12 2.13 2.14 2.15 2.16 2.17 2.18 2.19 2.20 2.21 2.22 2.23 2.24 2.25 "
WAITS="B C2 C3 D4 I2 I3"
ROOT_ONLY="H1 H2 H3 I12 I13 2.4 2.5 2.8 2.9 2.12 2.13 2.14 2.16 2.17 2.18 2.20 2.21 2.24 2.25"

complete user
listing "$S/w/user/root" >"$S/before-user"
rc=$(run_cp user complete-user)
[ "$(ids complete-user)" = "$ALL_IDS" ] && ok "check-parts: one line for each part, A1 to I10, and each item of list 2, in order" \
    || bad "check-parts: the lines are $(ids complete-user)"
bad_lines=
for i in $ALL_IDS; do
    s=$(status_of complete-user "$i"); want=ok
    [[ " $WAITS " == *" $i "* ]] && want=waits
    [[ " $ROOT_ONLY " == *" $i "* ]] && want=not
    [ "$s" = "$want" ] || bad_lines="$bad_lines $i=$s"
done
[ "$rc" = 0 ] && [ -z "$bad_lines" ] && ok "check-parts, not as root: a complete root says ok on every line it can read, waits for the operator's, not run for root's" \
    || bad "check-parts, not as root: exit $rc, lines off:$bad_lines"
listing "$S/w/user/root" >"$S/after-user"
cmp -s "$S/before-user" "$S/after-user" && ok "check-parts, not as root: the root's files and digests are the same after the run" || bad "check-parts, not as root: the root changed"

complete base
listing "$S/w/base/root" >"$S/before-root"
rc=$(run_cp base complete-root root)
bad_lines=
for i in $ALL_IDS; do
    s=$(status_of complete-root "$i"); want=ok
    [[ " $WAITS " == *" $i "* ]] && want=waits
    [ "$s" = "$want" ] || bad_lines="$bad_lines $i=$s"
done
[ "$rc" = 0 ] && [ -z "$bad_lines" ] && ok "check-parts, as root: a complete root says ok on every line but the operator's" \
    || bad "check-parts, as root: exit $rc, lines off:$bad_lines"; [ -z "$bad_lines" ] || sed 's/^/      | /' "$S/out/complete-root.txt"
listing "$S/w/base/root" >"$S/after-root"
# A4 runs the kit's program check, never the copy inside the root it reads.
grep -qx 'kit program check' "$S/w/base/calls" && [ ! -e "$S/w/base/image-check-ran" ] && [ "$(status_of complete-root A4)" = ok ] \
    && ok "check-parts A4: the kit's program check runs, never the image's own copy" || bad "check-parts A4: the image's program check ran, or the kit's did not"
cmp -s "$S/before-root" "$S/after-root" && [ -z "$(ls -A "$S/w/base/run")" ] \
    && ok "check-parts, as root: the root's files and digests are the same after the run, and sshd's throwaway key is gone" \
    || bad "check-parts, as root: the root changed, or the throwaway key stayed"
grep -q '^sshd -T -f .*/run/check-parts\.[^/ ]*/settings/etc/ssh/sshd_config -o HostKey=.* -C user=root' "$S/w/base/calls" \
    && ok "check-parts, as root: sshd reads a copy of the root's settings for root, with a throwaway key" || bad "check-parts: sshd was not asked as the list asks"

# h2_world NAME: a complete root whose settings sshd reads, in the build target's shape: the
# six in the root's own drop-in, the keyboard setting through a nested Include whose file is
# a link with an absolute target, and the first login's Match block. The machine reading
# holds other values at the same paths, which a reading of its files would take.
h2_world() {
    local w=$S/w/$1 r=$S/w/$1/root h=$S/w/$1/host
    complete "$1"; touch "$w/sshd-reads"
    printf 'Include /etc/ssh/sshd_config.d/*.conf\nAuthorizedKeysFile .ssh/authorized_keys2\nSubsystem sftp /usr/libexec/openssh/sftp-server\n' >"$r/etc/ssh/sshd_config"
    printf 'PasswordAuthentication no\nPermitRootLogin prohibit-password\nAuthorizedKeysFile .ssh/authorized_keys\nAuthorizedKeysCommand none\n' \
        >"$r/etc/ssh/sshd_config.d/10-weaver-appliance.conf"
    printf 'Include /etc/crypto-policies/back-ends/opensshserver.config\n' >"$r/etc/ssh/sshd_config.d/40-redhat-crypto-policies.conf"
    mkdir -p "$r/etc/crypto-policies/back-ends" "$r/usr/share/crypto-policies/DEFAULT"
    printf 'KbdInteractiveAuthentication no\n' >"$r/usr/share/crypto-policies/DEFAULT/opensshserver.txt"
    ln -s /usr/share/crypto-policies/DEFAULT/opensshserver.txt "$r/etc/crypto-policies/back-ends/opensshserver.config"
    chmod 0600 "$r"/etc/ssh/sshd_config.d/*.conf
    mkdir -p "$h/etc/ssh/sshd_config.d" "$h/etc/crypto-policies/back-ends"
    printf 'PasswordAuthentication yes\nAuthorizedKeysFile .ssh/authorized_keys .ssh/authorized_keys2\n' >"$h/etc/ssh/sshd_config.d/50-redhat.conf"
    printf 'KbdInteractiveAuthentication yes\n' >"$h/etc/crypto-policies/back-ends/opensshserver.config"
}
# h2_row DESC PREP STATUS REGEX [noread]: in an h2_world, PREP run in its world, check-parts
# as root says STATUS on H2 with REGEX, leaves nothing in its scratch folder, and, unless the
# copy could not be made, gives sshd the copy's own settings file.
h2_row() {
    local d=$1 prep=$2 want=$3 rx=$4 noread=${5:-} c rc call=yes
    c=h2-$(tr -c 'a-z0-9' '-' <<<"$d" | cut -c1-40); h2_world "$c"; (cd "$S/w/$c" && eval "$prep")
    rc=$(run_cp "$c" "$c" root)
    if [ -z "$noread" ]; then
        grep -F "sshd -T -f $S/w/$c/run/check-parts." "$S/w/$c/calls" | grep -qF '/settings/etc/ssh/sshd_config -o HostKey=' || call=no
    fi
    if [ "$(status_of "$c" H2)" = "$want" ] && grep -E '^H2 ' "$S/out/$c.txt" | grep -qE -- "$rx" && [ -z "$(ls -A "$S/w/$c/run")" ] && [ "$call" = yes ]; then
        ok "check-parts H2, on another root: $d"
    else
        bad "check-parts H2, on another root: $d: exit $rc, sshd given the copy: $call, scratch: $(ls -A "$S/w/$c/run" | tr '\n' ' ')"
        grep -E '^H2 ' "$S/out/$c.txt" | sed 's/^/      | /'
    fi
    chmod -R u+rwX "$S/w/$c" 2>/dev/null
}
h2_row "the root's own drop-ins, nested include and link read, not the machine reading's" : ok '^H2 +ok'
running h2-running; rc=$(run_cp h2-running h2-running root)
grep -qF "sshd -T -f $S/w/h2-running/root/etc/ssh/sshd_config -o HostKey=" "$S/w/h2-running/calls" \
    && ! grep -qF '/settings/etc/ssh/sshd_config' "$S/w/h2-running/calls" \
    && ok "check-parts H2, on the running machine: sshd reads /etc/ssh/sshd_config in place, with no copy" \
    || bad "check-parts H2, on the running machine: sshd was not given the machine's own settings file: exit $rc"
h2_row "the root's drop-in taken away reads missing, though the machine reading's sets a value" \
    'rm root/etc/ssh/sshd_config.d/10-weaver-appliance.conf' missing 'sshd reading passwordauthentication no'
h2_row "the nested include's file, behind a link, read under the root" \
    ': >root/usr/share/crypto-policies/DEFAULT/opensshserver.txt' missing 'sshd reading kbdinteractiveauthentication no'
h2_row "a Match block that gives the starting account a password, in a drop-in of any name, reads missing" \
    'printf "Match User weaver\n    PasswordAuthentication yes\n" >root/etc/ssh/sshd_config.d/95-other.conf' missing 'sshd reading passwordauthentication no for weaver$'
# A program that does not run is named with the first line it said. The line is read up
# to the scratch path it names: check-parts keeps 200 characters of it, and a suite run
# from a deeper folder, as in a perturbation driver's copy, puts its end past them.
h2_row "an ssh-keygen that cannot make the throwaway key is missing, with its words" \
    'touch ssh-keygen-fails' missing 'a throwaway key for sshd, which ssh-keygen did not make: Saving key "/' noread
h2_row "an sshd -T that does not run is missing, with its words" \
    'touch sshd-fails' missing 'sshd -T, which did not run: Unable to load host key: /'
h2_row "an sshd -T that does not run for the starting account is missing, with its words" \
    'touch sshd-fails.weaver' missing 'sshd -T for weaver, which did not run: Unable to load host key: /'
h2_row "an sshd -T that fails with no words is missing, with its status" \
    'touch sshd-silent' missing 'sshd -T, which did not run: it exited 255 and said nothing$'
h2_row "a relative Include is read under the root's /etc/ssh" \
    'sed -i "s#^Include /etc/ssh/sshd_config.d/#Include sshd_config.d/#" root/etc/ssh/sshd_config' ok '^H2 +ok'
h2_row "an Include that names nothing adds nothing, as for sshd" \
    'echo "Include /etc/ssh/nowhere/*.conf" >>root/etc/ssh/sshd_config' ok '^H2 +ok'
h2_row "a settings file the root holds that cannot be read is missing" \
    'chmod 0000 root/etc/ssh/sshd_config.d/10-weaver-appliance.conf' missing \
    "sshd's settings file /etc/ssh/sshd_config\.d/10-weaver-appliance\.conf, readable under the root" noread
h2_row "an included link whose target does not stand under the root is missing, though the machine reading holds it" \
    'rm root/usr/share/crypto-policies/DEFAULT/opensshserver.txt' missing \
    "sshd's settings file /etc/crypto-policies/back-ends/opensshserver\.config, readable under the root" noread
h2_row "an included link in a loop is missing once 40 links are followed" \
    'ln -sfn /etc/crypto-policies/back-ends/opensshserver.config root/etc/crypto-policies/back-ends/opensshserver.config' missing \
    "sshd's settings file /etc/crypto-policies/back-ends/opensshserver\.config, readable under the root" noread
h2_row "includes deeper than sshd's 16 are missing" \
    'mkdir -p root/etc/ssh/deep; for i in $(seq 1 18); do echo "Include /etc/ssh/deep/$((i + 1)).conf" >root/etc/ssh/deep/$i.conf; done; echo "Include /etc/ssh/deep/1.conf" >>root/etc/ssh/sshd_config' \
    missing "sshd's settings, with includes no deeper than 16" noread

grep -qx '0 missing, 0 not run, 0 unread, 0 last\.' "$S/out/complete-root.txt" \
    && ok "check-parts, as root: a complete root's last line counts 0 missing, 0 not run, 0 unread, 0 last" \
    || bad "check-parts: a complete root's last line: $(tail -n 1 "$S/out/complete-root.txt")"

# unread_row WHO PROGS IDS RX DESC [PREP]: a complete root, PREP run in its world, read with
# PROGS on no folder of the PATH. Exactly the lines IDS differ from the same root read with
# the full PATH, each says unread, the first holds RX, the last line counts them, and the
# exit is 3 where the full reading's was 0.
unread_row() {
    local who=$1 progs=$2 want_ids=$3 rx=$4 desc=$5 prep=${6:-:} c got= i miss= rc0 rc n
    c=unread-$(tr ' .' '-_' <<<"$progs")-$who
    complete "$c-full"; (cd "$S/w/$c-full" && eval "$prep")
    complete "$c"; (cd "$S/w/$c" && eval "$prep")
    rc0=$(run_cp "$c-full" "$c-full" "$who")
    # shellcheck disable=SC2086
    rc=$(DROP_PATH=$(path_without "$who" $progs) run_cp "$c" "$c" "$who")
    for i in $ALL_IDS; do [ "$(grep -E "^$i " "$S/out/$c.txt")" = "$(grep -E "^$i " "$S/out/$c-full.txt")" ] || got="$got $i"; done
    got=${got# }
    for i in $want_ids; do [ "$(status_of "$c" "$i")" = unread ] || miss="$miss $i"; done
    n=$(wc -w <<<"$want_ids")
    if [ "$got" = "$want_ids" ] && [ -z "$miss" ] && [ "$rc0" = 0 ] && [ "$rc" = 3 ] \
        && grep -E "^${want_ids%% *} " "$S/out/$c.txt" | grep -qE -- "$rx" \
        && tail -n 1 "$S/out/$c.txt" | grep -qxE "0 missing, [0-9]+ not run, $n unread, [0-9]+ last\."; then
        ok "check-parts $want_ids: $desc"
    else
        bad "check-parts $want_ids: $desc: exit $rc (full $rc0), lines changed: [$got], not unread: [$miss]"
        grep -E "^($(tr ' ' '|' <<<"$want_ids")) " "$S/out/$c.txt" | sed 's/^/      | /'; tail -n 1 "$S/out/$c.txt" | sed 's/^/      | /'
    fi
}
# A root with no rpm database: rpm would make one there, so it is not run.
complete nodb; rm -rf "$S/w/nodb/root/usr/lib/sysimage/rpm"
rc=$(run_cp nodb no-rpmdb root)
st=; for i in A1 A5 2.6 2.7 2.25; do st="$st$(status_of no-rpmdb "$i") "; done
[ "$rc" = 3 ] && [ "$st" = "unread unread unread unread unread " ] && ! grep -q '^rpm ' "$S/w/nodb/calls" && [ ! -e "$S/w/nodb/root/usr/lib/sysimage/rpm" ] \
    && grep -qE '^A1 +unread +Not read: cloud-init removed, since the root holds no rpm database\.$' "$S/out/no-rpmdb.txt" \
    && tail -n 1 "$S/out/no-rpmdb.txt" | grep -qxE '0 missing, [0-9]+ not run, 5 unread, [0-9]+ last\.' \
    && ok "check-parts: on a root with no rpm database the five package lines are unread, in words of their own, and rpm is not run, so it makes none" \
    || { bad "check-parts: a root with no rpm database: exit $rc, $st"; grep -E '^(A1|A5|2\.6|2\.7|2\.25) ' "$S/out/no-rpmdb.txt" | sed 's/^/      | /'; ls -R "$S/w/nodb/root/usr/lib/sysimage" 2>/dev/null | sed 's/^/      | /'; }
unread_row root rpm "A1 A5 2.6 2.7 2.25" '^A1 +unread +Not read: cloud-init removed, since rpm is not on this machine\.$' \
    "with no rpm on the machine reading, the five package lines are unread, not ok or missing"
unread_row user rpm "A1 A5 2.6 2.7" '^A1 +unread ' "with no rpm, not as root too, the four package lines are unread"
unread_row root systemctl "I1 I7 I8 I11 2.23" '^I1 +unread +Not read: NetworkManager\.service, enabled, since systemctl is not on this machine\.$' \
    "with no systemctl, every line that reads a unit's state is unread, I7's masks among them"
unread_row root systemctl "F4 I1 I7 I8 I11 2.23" '^F4 +unread +Not read: the unit weaver-appliance-requests\.service, enabled, since systemctl is not on this machine\.$' \
    "with no systemctl, a request unit that stands is unread too" \
    'mkdir -p root/etc/systemd/system && touch root/etc/systemd/system/weaver-appliance-requests.service && echo "weaver-appliance-requests.service enabled" >>units'
unread_row root systemd-analyze "I4" "^I4 +unread +Not read: coredump's settings, since systemd-analyze is not on this machine\.$" \
    "with no systemd-analyze, coredump's settings are unread"
unread_row root sshd "H2" "^H2 +unread +Not read: sshd's settings, since sshd is not on this machine\.$" "with no sshd, sshd's settings are unread"
unread_row root ssh-keygen "H2" "^H2 +unread +Not read: sshd's settings, read with a throwaway key, since ssh-keygen is not on this machine\.$" \
    "with no ssh-keygen, sshd's settings are unread"
unread_row root python3 "A4" "^A4 +unread +Not read: the stack's program check, since python3 is not on this machine\.$" \
    "with no python3, the stack's program check is unread"
unread_row root visudo "2.5" "^2\.5 +unread +Not read: the starting account's sudo rule as sudo reads it, since visudo is not on this machine\.$" \
    "with no visudo, the starting account's sudo rule is unread"
unread_row root ss "I9" '^I9 +unread +Not read: what listens on port 5355, since ss is not on this machine\.$' \
    "with no ss on the running machine, what listens on 5355 is unread" 'touch running'
# rpm -V that cannot read rootfiles' record leaves root's skeleton unread, never read as
# unchanged.
complete rpmv; touch "$S/w/rpmv/rpm-verify-fails"
rc=$(run_cp rpmv rpm-verify-fails root)
[ "$rc" = 3 ] && [ "$(status_of rpm-verify-fails 2.25)" = unread ] \
    && grep -qE "^2\.25 +unread +Not read: root's skeleton as rootfiles laid it, since rpm -V could not read its record \(exit 2: error: cannot open Packages database in /var/lib/rpm\)\.$" "$S/out/rpm-verify-fails.txt" \
    && ok "check-parts 2.25: rpm -V that cannot read rootfiles' record leaves the skeleton unread" \
    || { bad "check-parts 2.25: rpm -V failing: exit $rc"; grep -E '^2\.25 ' "$S/out/rpm-verify-fails.txt" | sed 's/^/      | /'; }
complete rpmvf; touch "$S/w/rpmvf/rpm-verifyf-fails"
rc=$(run_cp rpmvf rpm-verifyf-fails root)
[ "$rc" = 3 ] && [ "$(status_of rpm-verifyf-fails 2.25)" = unread ] \
    && grep -qE "^2\.25 +unread +Not read: /etc/skel/\.bashrc against its package, since rpm -V could not read it \(exit 2: error: cannot open Packages database in /var/lib/rpm\)\.$" "$S/out/rpm-verifyf-fails.txt" \
    && ok "check-parts 2.25: rpm -V that cannot read /etc/skel's record leaves it unread" \
    || { bad "check-parts 2.25: rpm -V -f failing: exit $rc"; grep -E '^2\.25 ' "$S/out/rpm-verifyf-fails.txt" | sed 's/^/      | /'; }
complete unread-mixed; sed -i s/^VERSION_ID=45/VERSION_ID=44/ "$S/w/unread-mixed/root/etc/os-release"
rc=$(DROP_PATH=$(path_without root rpm) run_cp unread-mixed unread-mixed root)
[ "$rc" = 1 ] && grep -qx 'A1    missing  Fedora 45, the release reads 44, and not read: cloud-init removed, since rpm is not on this machine' "$S/out/unread-mixed.txt" \
    && grep -qx '1 missing, 0 not run, 4 unread, 0 last\.' "$S/out/unread-mixed.txt" \
    && ok "check-parts A1: a line with something missing says missing, naming what it could not read beside, and the exit is 1" \
    || { bad "check-parts A1: missing beside unread: exit $rc"; grep -E '^A1 ' "$S/out/unread-mixed.txt" | sed 's/^/      | /'; tail -n 1 "$S/out/unread-mixed.txt" | sed 's/^/      | /'; }

# mutate IDS DESC CMD REGEX: in a fresh complete root, CMD changes one part. As root,
# exactly the lines IDS differ from the complete root's, each says missing, and the first
# holds REGEX.
mutate() {
    local want_ids=$1 desc=$2 cmd=$3 rx=$4 who=${5:-root} c w r got= base=complete-root i rc
    c=mut-$(tr ' .' '-_' <<<"$want_ids")-$RANDOM; complete "$c"; w=$S/w/$c; r=$w/root
    (cd "$w" && eval "$cmd")
    rc=$(run_cp "$c" "$c" "$who")
    [ "$who" = root ] || base=complete-user
    for i in $ALL_IDS; do
        [ "$(grep -E "^$i " "$S/out/$c.txt")" = "$(grep -E "^$i " "$S/out/$base.txt")" ] || got="$got $i"
    done
    got=${got# }
    local first=${want_ids%% *} miss=
    for i in $want_ids; do [ "$(status_of "$c" "$i")" = missing ] || miss="$miss $i"; done
    if [ "$got" = "$want_ids" ] && [ -z "$miss" ] && [ "$rc" = 1 ] && grep -E "^$first " "$S/out/$c.txt" | grep -qE -- "$rx"; then
        ok "check-parts $want_ids: $desc"
    else
        bad "check-parts $want_ids: $desc: exit $rc, lines changed: [$got], not missing: [$miss]"; grep -E "^($(tr ' ' '|' <<<"$want_ids")) " "$S/out/$c.txt" | sed 's/^/      | /'
    fi
}
mutate A1 "another release is missing" 'sed -i s/^VERSION_ID=45/VERSION_ID=44/ root/etc/os-release' 'Fedora 45, the release reads 44'
mutate "A1 2.6" "cloud-init installed is missing" 'echo cloud-init >>packages' 'cloud-init removed'
mutate A2 "a program the walk calls is missing" 'rm root/usr/bin/mkfs.ext4' 'the program mkfs.ext4'
mutate A2 "mokutil, which the walk leaves to W3, is still a part" 'rm root/usr/bin/mokutil' 'the program mokutil'
mutate A3 "a program the survey calls is missing" 'rm root/usr/bin/modinfo' 'the program modinfo'
mutate A4 "the stack's program check refusing is missing" 'touch program-check-fails' 'the program check refuses: decommission.sh:1160'
mutate A5 "sudo not installed is missing" 'printf "coreutils\nrootfiles\n" >packages' 'the package sudo'
mutate A5 "no libgomp, which shell-con's Python needs, is missing" 'rm root/usr/lib64/libgomp.so.1*' 'the 64-bit library /usr/lib64/libgomp\.so\.1, from the package libgomp'
mutate A5 "libgomp's link leading nowhere is missing, whatever rpm says" 'echo libgomp >>packages; rm root/usr/lib64/libgomp.so.1.0.0' 'the 64-bit library /usr/lib64/libgomp'
mutate A5 "a 32-bit libgomp in its place is missing, whatever rpm says" 'echo libgomp >>packages; printf "\177ELF\1\1" >root/usr/lib64/libgomp.so.1.0.0' 'the 64-bit library /usr/lib64/libgomp'
mutate A6 "/etc/shells naming nologin is missing" 'echo /usr/sbin/nologin >>root/etc/shells' '/etc/shells naming no nologin'
mutate A7 "a quota tool is missing" 'rm root/usr/bin/setquota' 'the program setquota'
mutate A8 "no nmtui is missing" 'rm root/usr/bin/nmtui' 'the program nmtui'
mutate C1 "a member of the stack is missing" 'rm root/opt/weaver/bin/weaver-gate' '/opt/weaver/bin/weaver-gate'
mutate C1 "the install's record without its line is missing" 'echo x >root/etc/weaver/stack/install-tuple' "the install's record"
mutate C4 "a compiler is missing" 'printf "#!/bin/sh\n" >root/usr/bin/gcc && chmod 0755 root/usr/bin/gcc' 'no compiler, but gcc stand'
mutate D1 "a connector account with a login shell is missing" 'sed -i "s|^weaver-gatecon:\(.*\):/usr/sbin/nologin|weaver-gatecon:\1:/bin/bash|" root/etc/passwd' 'with no login shell, not /bin/bash'
mutate D1 "a connector account in another group is missing" 'echo "wheel:x:10:weaver-admincon" >>root/etc/group' 'the account weaver-admincon, in no other group'
mutate D1 "a connector account whose group has a member is missing" 'sed -i "s/^weaver-gatecon:x:981:$/weaver-gatecon:x:981:root/" root/etc/group' 'a group of its own and no member'
mutate D2 "the pair account with uid 0 is missing" 'sed -i "s/^weaver-pair:x:983:983/weaver-pair:x:0:983/" root/etc/passwd && sed -i "/exchange/d" owners' 'with a system uid, not 0'
mutate "D2 D5" "the pair account at UID_MIN is missing, and the weaver-admin account above it too" 'sed -i "s/^UID_MIN .*/UID_MIN 983/" root/etc/login.defs' 'with a system uid, not 983'
mutate D3 "no nobody is missing" 'sed -i "/^nobody:/d" root/etc/passwd' 'the account nobody'
mutate E "a pairing folder of the wrong mode is missing" 'chmod 0755 root/etc/weaver-web/pairing/gate' 'the folder /etc/weaver-web/pairing/gate, owned by weaver-gatecon, mode 0700'
mutate E "a pairing folder of the wrong owner is missing" 'sed -i "/exchange/d" owners' 'the folder /etc/weaver-web/pairing/exchange, owned by weaver-pair, mode 0755'
mutate E "a pairing folder on another filesystem is missing" 'echo "$r/etc/weaver-web/pairing/admin 2050" >devices' 'the folder /etc/weaver-web/pairing/admin, on the root filesystem'
mutate F1 "a connector that differs from the install's is missing" 'echo changed >>root/opt/weaver-web/bin/admin-con' '/opt/weaver-web/bin/admin-con, as the install laid it'
mutate F1 "a connector that is not executable is missing" 'chmod 0644 root/opt/weaver-web/bin/gate-con' 'the file /opt/weaver-web/bin/gate-con'
mutate F2 "no survey is missing" 'rm root/opt/weaver-appliance/bin/weaver-survey' 'the file /opt/weaver-appliance/bin/weaver-survey'
mutate F3 "a stamp whose version is not two numbers is missing" 'echo "appliance.version = test" >root/etc/weaver-appliance/stamp' 'one line appliance.version = N.N'
mutate F3 "no MANIFEST is missing" 'rm root/etc/weaver-appliance/MANIFEST' 'the MANIFEST'
mutate F4 "a request unit that stands and is not enabled is missing" 'mkdir -p root/etc/systemd/system && touch root/etc/systemd/system/weaver-appliance-requests.service' 'enabled, since it stands'
mutate G1 "a folder on the way closed to others is missing" 'chmod 0750 root/opt/weaver-appliance' 'the folder /opt/weaver-appliance, open to others'
mutate G1 "the walk's network reader not installed is missing" 'rm root/opt/weaver-appliance/libexec/weaver-setup/read-net.py' 'the file /opt/weaver-appliance/libexec/weaver-setup/read-net.py'
mutate G1 "an installed walk that differs from this one is missing" 'echo "# changed" >>root/opt/weaver-appliance/libexec/weaver-setup/read-lines.py' "the same as this repository's walk/read-lines.py"
mutate G2 "a setting outside its words is missing" 'sed -i s/^WALK_RUNNER=root/WALK_RUNNER=maybe/ root/opt/weaver-appliance/libexec/weaver-setup/settings' 'WALK_RUNNER as root or sudo, not maybe'
mutate G3 "a card list line that is not a capability is missing" 'echo eight >>root/etc/weaver-setup/card-capabilities' 'one capability a line'
mutate G4 "a prompt that differs from the walk's is missing" 'echo "# changed" >>root/etc/profile.d/weaver-setup-prompt.sh' "the same as this repository's walk/setup-prompt.sh"
mutate H2 "an SSH setting that admits passwords is missing" 'sed -i "s/^passwordauthentication no/passwordauthentication yes/" sshd-T' 'sshd reading passwordauthentication no'
mutate H2 "the first login's drop-in of earlier makings, standing, is missing" 'printf "Match User weaver\n    PasswordAuthentication yes\n" >root/etc/ssh/sshd_config.d/90-weaver-first-login.conf' '/etc/ssh/sshd_config.d/90-weaver-first-login.conf still stands'
mutate H4 "no preset of the appliance's, so Fedora's enables sshd at the first boot, is missing" 'rm root/etc/systemd/system-preset/10-weaver-appliance.preset' 'the preset disable sshd.service, which a first boot reads, not enable'
mutate H4 "a preset read before the appliance's that enables sshd is missing" 'echo "enable sshd.*" >root/etc/systemd/system-preset/05-other.preset' 'the preset disable sshd.service, which a first boot reads, not enable, the preset disable sshd.socket, which a first boot reads, not enable'
mutate H4 "a preset in /usr that /etc does not hide, read first, enabling sshd is missing" 'echo "enable sshd.service" >root/usr/lib/systemd/system-preset/01-vendor.preset' 'the preset disable sshd.service, which a first boot reads, not enable$'
mutate H4 "the appliance's preset hidden by an empty one of its name in /etc is missing" 'mkdir -p root/usr/lib/systemd/system-preset && mv root/etc/systemd/system-preset/10-weaver-appliance.preset root/usr/lib/systemd/system-preset/ && : >root/etc/systemd/system-preset/10-weaver-appliance.preset' 'sshd.service, which a first boot reads, not enable'
mutate H4 "with no preset at all, systemd enables every unit, and that is missing" 'rm -rf root/etc/systemd/system-preset root/usr/lib/systemd/system-preset' 'the preset disable sshd.service, which a first boot reads, not enable, the preset disable sshd.socket, which a first boot reads, not enable$'
mutate I10 "no drop-in for no-auto-default, so every wired card comes up by DHCP, is missing" 'rm root/etc/NetworkManager/conf.d/50-weaver-appliance.conf' "NetworkManager's no-auto-default=\*, in a drop-in, not unset"
mutate I10 "a later drop-in that names one card is missing" 'printf "[main]\nno-auto-default=52:54:00:aa:01:01\n" >root/etc/NetworkManager/conf.d/60-other.conf' 'not 52:54:00:aa:01:01'
mutate I10 "the key under another section is missing" 'sed -i "s/^\[main\]/[device]/" root/etc/NetworkManager/conf.d/50-weaver-appliance.conf' 'not unset'
mutate I10 "a list changed by -= is missing" 'printf "[main]\nno-auto-default-=*\n" >root/etc/NetworkManager/conf.d/60-other.conf' 'set whole, not changed by \+= or -='
mutate "I10 2.8" "the file NetworkManager writes itself, read last, unsetting it is missing" 'mkdir -p root/var/lib/NetworkManager && printf "[main]\nno-auto-default=\n" >root/var/lib/NetworkManager/NetworkManager-intern.conf' 'not unset'
mutate I10 "the appliance's drop-in hidden by an empty one of its name in /etc is missing" 'mkdir -p root/run/NetworkManager/conf.d && mv root/etc/NetworkManager/conf.d/50-weaver-appliance.conf root/run/NetworkManager/conf.d/ && : >root/etc/NetworkManager/conf.d/50-weaver-appliance.conf' 'not unset'
# NetworkManager reads /usr/lib's and /run's drop-ins and its main file before the drop-ins
# of /etc, and /etc's hides /run's of the same name.
complete nmo; r=$S/w/nmo/root; mkdir -p "$r/run/NetworkManager/conf.d"
printf '[main]\nno-auto-default=\n' >"$r/usr/lib/NetworkManager/conf.d/90-vendor.conf"
printf '[main]\nno-auto-default=eth9\n' >"$r/etc/NetworkManager/NetworkManager.conf"
printf '[main]\nno-auto-default=\n' >"$r/run/NetworkManager/conf.d/50-weaver-appliance.conf"
rc=$(run_cp nmo nm-order root)
[ "$(status_of nm-order I10)" = ok ] && ok "check-parts I10: /usr/lib's, /run's and the main file's values are read before /etc's drop-ins, and /etc's hides /run's of its name" \
    || { bad "check-parts I10: NetworkManager's order"; grep -E '^I10 ' "$S/out/nm-order.txt" | sed 's/^/      | /'; }
mutate 2.23 "sshd.service enabled in the appliance is missing" 'sed -i "s/^sshd.service disabled/sshd.service enabled/" units' 'sshd.service off, not enabled'
mutate 2.23 "sshd.socket enabled in the appliance is missing" 'sed -i "s/^sshd.socket disabled/sshd.socket enabled/" units' 'sshd.socket off, not enabled'
mutate "H3 2.4 2.24" "root's authorized_keys in the appliance is missing" 'mkdir -p root/root/.ssh && touch root/root/.ssh/authorized_keys' '/root/.ssh/authorized_keys still stands'
mutate I1 "NetworkManager not enabled is missing" 'sed -i "s/^NetworkManager.service enabled/NetworkManager.service disabled/" units' 'NetworkManager.service, enabled'
mutate I4 "no crash-dump drop-in is missing" 'rm root/etc/systemd/coredump.conf.d/50-weaver-appliance.conf' "coredump's Storage=none"
mutate "I5 2.15" "another hostname is missing" 'echo fedora >root/etc/hostname' 'the hostname weaver-appliance, not fedora'
mutate I7 "an updater left enabled is missing" 'sed -i "s/^dnf-makecache.timer masked/dnf-makecache.timer enabled/" units' 'dnf-makecache.timer masked, not enabled'
mutate I8 "no address lines script is missing" 'rm root/etc/NetworkManager/dispatcher.d/50-weaver-address' 'the file /etc/NetworkManager/dispatcher.d/50-weaver-address'
mutate I8 "an address lines script that others may write is missing" 'chmod 0775 root/etc/NetworkManager/dispatcher.d/50-weaver-address' 'the file /etc/NetworkManager/dispatcher.d/50-weaver-address, owned by root, mode 0755'
mutate I8 "an address lines script that differs from this one is missing" 'echo "# changed" >>root/etc/NetworkManager/dispatcher.d/50-weaver-address' "the same as this repository's walk/address-issue"
mutate C1 "no weaver-admin-service is missing" 'rm root/opt/weaver/bin/weaver-admin-service' '/opt/weaver/bin/weaver-admin-service'
mutate C1 "no loop launcher is missing" 'rm root/opt/weaver/bin/weaver-loop-launch' '/opt/weaver/bin/weaver-loop-launch'
mutate C1 "no tool shell-con is missing" 'rm root/opt/weaver/bin/weaver-shell-con' '/opt/weaver/bin/weaver-shell-con'
mutate C1 "no loop runner is missing" 'rm root/opt/weaver/lib/weaver-loop/runner.py' 'the file /opt/weaver/lib/weaver-loop/runner.py'
mutate C1 "no loop grant is missing" 'rm root/opt/weaver/lib/weaver-loop/grant' 'the file /opt/weaver/lib/weaver-loop/grant'
mutate C1 "a pycache folder that holds a file is missing" 'touch root/opt/weaver/lib/weaver-loop-pycache/x' 'the folder /opt/weaver/lib/weaver-loop-pycache, empty'
mutate C1 "a loop grant with no interpreter is missing" 'sed -i /^interpreter/d root/opt/weaver/lib/weaver-loop/grant' 'the loop grant, naming an interpreter'
mutate C1 "a Python updated after the install is missing" 'echo later >>root/usr/bin/python3.99' "the loop grant's interpreter /usr/bin/python3.99, as it was at the install"
mutate C1 "a library the loop grant names and the image lacks is missing" 'rm root/usr/lib64/loop-library.so' "the loop grant's /usr/lib64/loop-library.so"
mutate C1 "a Python library folder the image lacks is missing" 'rmdir root/usr/lib64/python3.99' "the loop grant's /usr/lib64/python3.99"
mutate D5 "no weaver-admin account is missing" 'sed -i "/^weaver-admin:/d" root/etc/passwd' 'the account weaver-admin'
mutate D5 "a weaver-admin account with a login shell is missing" 'sed -i "s|^weaver-admin:x:984:984::/:/usr/sbin/nologin|weaver-admin:x:984:984::/:/bin/bash|" root/etc/passwd' 'the account weaver-admin, with no login shell, not /bin/bash'
mutate E "pairing/admin that is not root's is missing" 'echo "$r/etc/weaver-web/pairing/admin 982" >>owners' 'the folder /etc/weaver-web/pairing/admin, owned by root, mode 0700'
mutate I11 "no socket unit for the weaver-admin service is missing" 'rm root/etc/systemd/system/weaver-admin.socket' 'the file /etc/systemd/system/weaver-admin\.socket'
mutate I11 "a service unit whose ExecStart names another program is missing" 'sed -i "s|^ExecStart=.*|ExecStart=/opt/weaver/bin/weaver-admin|" root/etc/systemd/system/weaver-admin.service' "/etc/systemd/system/weaver-admin\\.service, with one ExecStart= naming /opt/weaver/bin/weaver-admin-service"
mutate I11 "a service unit with a second ExecStart is missing" 'echo "ExecStart=/bin/true" >>root/etc/systemd/system/weaver-admin.service' "/etc/systemd/system/weaver-admin\\.service, with one ExecStart= naming /opt/weaver/bin/weaver-admin-service"
mutate I11 "a service unit with no ExecStart is missing" 'sed -i "/^ExecStart=/d" root/etc/systemd/system/weaver-admin.service' "/etc/systemd/system/weaver-admin\\.service, with one ExecStart= naming /opt/weaver/bin/weaver-admin-service"
mutate I11 "the service not enabled is missing" 'sed -i "s/^weaver-admin.service enabled/weaver-admin.service disabled/" units' 'weaver-admin\.service enabled, not disabled'
mutate I11 "a unit others may write is missing" 'chmod 0666 root/etc/systemd/system/weaver-admin.socket' 'the file /etc/systemd/system/weaver-admin\.socket, owned by root, mode 0644'
mutate I11 "the service's socket not enabled is missing" 'sed -i "s/^weaver-admin.socket enabled/weaver-admin.socket disabled/" units' 'weaver-admin\.socket enabled, not disabled'
U11=root/etc/systemd/system/weaver-admin.service
mutate I11 "the service's ExecStart outside [Service] is missing" 'printf "[Unit]\nExecStart=/opt/weaver/bin/weaver-admin-service\n" >"$U11.new" && grep -v ^ExecStart= "$U11" | cat - "$U11.new" >"$U11.all" && cat "$U11.all" >"$U11" && rm "$U11.new" "$U11.all"' "/etc/systemd/system/weaver-admin\\.service, with one ExecStart= naming"
mutate I11 "a second ExecStart of the service spelled with blanks is missing" 'printf "[Service]\nExecStart = /bin/true\n" >>"$U11"' "/etc/systemd/system/weaver-admin\\.service, with one ExecStart= naming"
mutate I11 "a continued line in the service's unit is missing" 'printf "Environment=A=b \\\\\nUser=root\n" >>"$U11"' "/etc/systemd/system/weaver-admin\\.service, with no line continued"
mutate I11 "a drop-in folder of the service's unit is missing" 'mkdir -p "$U11.d"' "not /etc/systemd/system/weaver-admin\.service\.d"
mutate I11 "a drop-in folder of the socket's unit is missing" 'mkdir -p root/run/systemd/system/weaver-admin.socket.d' "not /run/systemd/system/weaver-admin\.socket\.d"
mutate I11 "a file of the service's name in another folder is missing" 'mkdir -p root/etc/systemd/system.control && cp -p "$U11" root/etc/systemd/system.control/' "not /etc/systemd/system\.control/weaver-admin\.service"
mutate "I6 I11" "a drop-in folder of the dash prefix that both share is missing" 'mkdir -p root/usr/lib/systemd/system/weaver-.service.d' "not /usr/lib/systemd/system/weaver-\.service\.d"
mutate "F1 I6" "no record of the connectors is missing" 'rm root/etc/weaver/stack/connectors' "the stack's record of the connectors, /etc/weaver/stack/connectors"
mutate I6 "admin-con's unit running it as another account is missing" 'sed -i "s/^User=weaver-admincon$/User=root/" "root/etc/systemd/system/weaver-web-admin-con@.service"' "admin-con's unit running it as weaver-admincon"
mutate I6 "admin-con's unit running it in another group is missing" 'sed -i "s/^Group=weaver-admincon$/Group=weaver-pair/" "root/etc/systemd/system/weaver-web-admin-con@.service"' "admin-con's unit running it in the group weaver-admincon"
mutate I6 "admin-con's unit reading the unescaped instance's config is missing" 'sed -i "s|connectors/%i/admin|connectors/%I/admin|" "root/etc/systemd/system/weaver-web-admin-con@.service"' "admin-con's unit reading the config at /etc/weaver-web/connectors/%i/admin/admin-con\\.toml"
U6=root/etc/systemd/system/weaver-web-admin-con@.service
mutate I6 "a later assignment running admin-con as another account is missing" 'printf "User=root\n" >>"$U6"' "admin-con's unit running it as weaver-admincon"
mutate I6 "the account and group outside [Service] are missing" 'sed -i "s/^\[Service\]$/[Unit]/; s/^ExecStart=/[Service]\nExecStart=/" "$U6"' "admin-con's unit running it as weaver-admincon"
mutate I6 "an assignment spelled with blanks is missing" 'sed -i "s/^User=weaver-admincon$/User = weaver-admincon/" "$U6"' "admin-con's unit running it as weaver-admincon"
mutate I6 "a command with a prefix is missing" 'sed -i "s|^ExecStart=/|ExecStart=+/|" "$U6"' "admin-con's unit reading the config at"
mutate I6 "a continued line is missing" 'printf "Environment=A=b \\\\\nUser=root\n" >>"$U6"' "admin-con's unit with no line continued"
mutate I6 "DynamicUser is missing" 'printf "DynamicUser=yes\n" >>"$U6"' "admin-con's unit with no DynamicUser"
mutate I6 "a drop-in folder of admin-con's unit is missing" 'mkdir -p "$U6.d"' "not /etc/systemd/system/weaver-web-admin-con@\.service\.d"
mutate I6 "a drop-in folder of a dash prefix is missing" 'mkdir -p root/usr/lib/systemd/system/weaver-web-.service.d' "not /usr/lib/systemd/system/weaver-web-\.service\.d"
mutate "I6 I11" "a folder of every service's drop-ins outside /usr/lib is missing" 'mkdir -p root/etc/systemd/system/service.d' "not /etc/systemd/system/service\.d"
mutate I6 "admin-con's unit in system.control is missing" 'mkdir -p root/etc/systemd/system.control && cp -p "$U6" root/etc/systemd/system.control/' "not /etc/systemd/system\.control/weaver-web-admin-con@\.service"
mutate I6 "a file of an instance of admin-con is missing" 'mkdir -p root/usr/lib/systemd/system && cp -p "$U6" root/usr/lib/systemd/system/weaver-web-admin-con@alpha.service' "not /usr/lib/systemd/system/weaver-web-admin-con@alpha\.service"
mutate I6 "a drop-in folder for an instance of admin-con is missing" 'mkdir -p root/etc/systemd/system/weaver-web-admin-con@alpha.service.d' "not /etc/systemd/system/weaver-web-admin-con@alpha\.service\.d"
mutate "I6 I11" "the distribution's drop-in assigning User is missing" 'mkdir -p root/usr/lib/systemd/system/service.d && printf "[Service]\nUser=root\n" >root/usr/lib/systemd/system/service.d/50-x.conf' "/usr/lib/systemd/system/service\.d/50-x\.conf setting TimeoutStopFailureMode alone, not User=root"
mutate "I6 I11" "the distribution's drop-in with a command before the service's is missing" 'mkdir -p root/usr/lib/systemd/system/service.d && printf "[Service]\nTimeoutStopFailureMode=abort\nExecStartPre=/bin/true\n" >root/usr/lib/systemd/system/service.d/50-x.conf' "setting TimeoutStopFailureMode alone, not ExecStartPre=/bin/true"
mutate "I6 I11" "the distribution's drop-in with a continued line is missing" 'mkdir -p root/usr/lib/systemd/system/service.d && printf "[Service]\nTimeoutStopFailureMode=\\\\\nabort\n" >root/usr/lib/systemd/system/service.d/50-x.conf' "setting TimeoutStopFailureMode alone"
mutate "I6 I11" "the distribution's drop-in that is not a plain file is missing" 'mkdir -p root/usr/lib/systemd/system/service.d && ln -s /dev/null root/usr/lib/systemd/system/service.d/50-x.conf' "/usr/lib/systemd/system/service\.d/50-x\.conf as a plain file"
# The distribution's own drop-in for every service, in /usr/lib as Fedora 45 ships it, leaves
# both services as they are, and so does a unit whose name only begins with the service's.
complete vsd
( cd "$S/w/vsd" && mkdir -p root/usr/lib/systemd/system/service.d \
    && printf '# Fedora\n\n[Service]\nTimeoutStopFailureMode=abort\n' >root/usr/lib/systemd/system/service.d/10-timeout-abort.conf \
    && : >root/usr/lib/systemd/system/weaver-admin-other.service )
rc=$(run_cp vsd vsd root)
if [ "$rc" = 0 ] && [ "$(grep -E '^I(6|11) ' "$S/out/vsd.txt")" = "$(grep -E '^I(6|11) ' "$S/out/complete-root.txt")" ]; then
    ok "check-parts I6 I11: the distribution's own drop-in is ok"
else
    bad "check-parts I6 I11: the distribution's own drop-in: exit $rc"; grep -E '^I(6|11) ' "$S/out/vsd.txt" | sed 's/^/      | /'
fi
mutate I6 "no unit for admin-con is missing" 'rm "root/etc/systemd/system/weaver-web-admin-con@.service"' 'the file /etc/systemd/system/weaver-web-admin-con@\.service'
mutate I6 "a unit for admin-con that differs from this one is missing" 'echo "# changed" >>"root/etc/systemd/system/weaver-web-admin-con@.service"' "/etc/systemd/system/weaver-web-admin-con@\\.service, as the install laid it"
mutate I6 "a unit for admin-con others may write is missing" 'chmod 0666 "root/etc/systemd/system/weaver-web-admin-con@.service"' 'the file /etc/systemd/system/weaver-web-admin-con@\.service, owned by root, mode 0644'
mutate I6 "no path unit for gate-con is missing" 'rm "root/etc/systemd/system/weaver-web-gate-con@.path"' 'the file /etc/systemd/system/weaver-web-gate-con@\.path'
mutate I6 "no service unit for gate-con is missing" 'rm "root/etc/systemd/system/weaver-web-gate-con@.service"' 'the file /etc/systemd/system/weaver-web-gate-con@\.service'
mutate I6 "a path unit for gate-con that differs from this one is missing" 'echo "# changed" >>"root/etc/systemd/system/weaver-web-gate-con@.path"' "/etc/systemd/system/weaver-web-gate-con@\\.path, as the install laid it"
mutate I6 "a service unit for gate-con that differs from this one is missing" 'sed -i "s|/etc/weaver/%i|/etc/weaver/%I|g" "root/etc/systemd/system/weaver-web-gate-con@.service"' "/etc/systemd/system/weaver-web-gate-con@\\.service, as the install laid it"
mutate I6 "a gate-con unit others may write is missing" 'chmod 0666 "root/etc/systemd/system/weaver-web-gate-con@.service"' 'the file /etc/systemd/system/weaver-web-gate-con@\.service, owned by root, mode 0644'
mutate I6 "an instance of gate-con's path unit enabled before an agent is made is missing" 'mkdir -p root/etc/systemd/system/multi-user.target.wants && ln -s /etc/systemd/system/weaver-web-gate-con@.path "root/etc/systemd/system/multi-user.target.wants/weaver-web-gate-con@first.path"' \
    "no instance of gate-con's units enabled before an agent is made, not /etc/systemd/system/multi-user\\.target\\.wants/weaver-web-gate-con@first\\.path"
mutate I6 "an instance of gate-con's service enabled before an agent is made is missing" 'mkdir -p root/etc/systemd/system/multi-user.target.wants && ln -s /etc/systemd/system/weaver-web-gate-con@.service "root/etc/systemd/system/multi-user.target.wants/weaver-web-gate-con@first.service"' \
    "no instance of gate-con's units enabled before an agent is made, not /etc/systemd/system/multi-user\\.target\\.wants/weaver-web-gate-con@first\\.service"
mutate I6 "an instance of admin-con enabled before the walk is missing" 'mkdir -p root/etc/systemd/system/multi-user.target.wants && ln -s /etc/systemd/system/weaver-web-admin-con@.service "root/etc/systemd/system/multi-user.target.wants/weaver-web-admin-con@first.service"' \
    "no instance of admin-con's unit enabled before the walk, not /etc/systemd/system/multi-user\\.target\\.wants/weaver-web-admin-con@first\\.service"
mutate I8 "no unit for the address lines at boot is missing" 'rm root/etc/systemd/system/weaver-address-issue.service' 'the file /etc/systemd/system/weaver-address-issue.service'
mutate I8 "a unit for the address lines that differs from this one is missing" 'echo "# changed" >>root/etc/systemd/system/weaver-address-issue.service' "the same as this repository's walk/weaver-address-issue.service"
mutate I8 "the address lines' unit not enabled is missing" 'sed -i "s/^weaver-address-issue.service enabled/weaver-address-issue.service disabled/" units' 'weaver-address-issue.service enabled, not disabled'
mutate I8 "no tmpfiles line for the address lines' folder is missing" 'rm root/etc/tmpfiles.d/weaver-address-issue.conf' 'the file /etc/tmpfiles.d/weaver-address-issue.conf'
mutate I8 "a tmpfiles line others may write is missing" 'chmod 0666 root/etc/tmpfiles.d/weaver-address-issue.conf' 'the file /etc/tmpfiles.d/weaver-address-issue.conf'
mutate I8 "a tmpfiles line that differs from this one is missing" 'echo "# changed" >>root/etc/tmpfiles.d/weaver-address-issue.conf' "the same as this repository's walk/weaver-address-issue-tmpfiles.conf"
mutate I12 "no settings for auditd is missing" 'rm root/etc/audit/auditd.conf' 'the file /etc/audit/auditd.conf'
mutate I12 "an auditd that suspends itself near a full disk, as Fedora's does, is missing" 'sed -i "s/^admin_space_left_action = .*/admin_space_left_action = SUSPEND/" root/etc/audit/auditd.conf' 'admin_space_left_action = rotate in /etc/audit/auditd.conf, not SUSPEND'
mutate I12 "an auditd that suspends itself on a full disk is missing" 'sed -i "s/^disk_full_action = .*/disk_full_action = SUSPEND/" root/etc/audit/auditd.conf' 'disk_full_action = rotate in /etc/audit/auditd.conf, not SUSPEND'
mutate I12 "a later line that suspends auditd again is missing" 'echo "Disk_Full_Action = halt" >>root/etc/audit/auditd.conf' 'not halt'
mutate I12 "a line with no spaces, which auditd does not start on, is missing" 'echo "freq=50" >>root/etc/audit/auditd.conf' 'not line [0-9]+:freq=50'
mutate I13 "no module of ours in the policy is missing" 'rm -r root/var/lib/selinux/targeted/active/modules/400/weaver' 'the SELinux module weaver, loaded'
mutate I13 "a module that is switched off is missing" 'mkdir root/var/lib/selinux/targeted/active/modules/disabled; : >root/var/lib/selinux/targeted/active/modules/disabled/weaver' 'the SELinux module weaver, loaded'
mutate I13 "a loaded policy with no label for a program is missing" 'sed -i "/weaver-state/d" root/etc/selinux/targeted/contexts/files/file_contexts' 'a label for /opt/weaver/bin/weaver-state in the loaded policy'
mutate I13 "a program with another label is missing" 'sed -i "/bin.weaver-gate /s/ .*/ bin_t/" labels' '/opt/weaver/bin/weaver-gate with the label weaver_gate_exec_t, not bin_t'
mutate I13 "a connector with another label is missing" 'sed -i "/admin-con /s/ .*/ usr_t/" labels' '/opt/weaver-web/bin/admin-con with the label weaver_admincon_exec_t, not usr_t'
mutate I13 "a library that kept a temporary folder's label is missing" 'echo "$w/root/opt/weaver/lib/weaver-loop/grant user_tmp_t" >>labels' 'not /opt/weaver/lib/weaver-loop/grant with the label user_tmp_t'
mutate I13 "a file with no label is missing" 'echo "$w/root/opt/weaver/lib/weaver-loop/grant ?" >>labels' 'not /opt/weaver/lib/weaver-loop/grant with the label no-label'
mutate I13 "a setting of the agent's with another label is missing" 'echo "$w/root/etc/weaver/stack/install-tuple etc_t" >>labels' 'not /etc/weaver/stack/install-tuple with the label etc_t'
# A folder that cannot be read whole leaves I13 unread, never ok, one row for each of the
# three it reads. Other lines scan the same folders, so I13's line is read alone.
for d in opt/weaver opt/weaver-web etc/weaver; do
    c=labels-$(tr / - <<<"$d"); complete "$c"; mkdir -p "$S/w/$c/root/$d/held"; chmod 000 "$S/w/$c/root/$d/held"
    rc=$(run_cp "$c" "$c" root)
    chmod 0755 "$S/w/$c/root/$d/held"
    [ "$rc" != 0 ] && grep -qE "^I13 +unread +Not read: every label under /$d, which could not be read whole\.\$" "$S/out/$c.txt" \
        && ok "check-parts I13: labels under /$d that cannot be read whole are unread, never right" \
        || { bad "check-parts I13: labels under /$d not read whole: exit $rc"; grep -E '^I13 ' "$S/out/$c.txt" | sed 's/^/      | /'; }
done
# A look at a label that fails leaves I13 unread, and what awk said stands in the output. The
# stand-in awk fails at the Nth call whose words hold the text, both named in the world.
mkdir -p "$S/awk-fails"
cat >"$S/awk-fails/awk" <<'X'
#!/bin/bash
if [ -s "$MAKE_WORLD/awk-fails" ]; then
    read -r nth text <"$MAKE_WORLD/awk-fails"
    if [[ "$*" == *"$text"* ]]; then
        echo call >>"$MAKE_WORLD/awk-calls"
        [ "$(wc -l <"$MAKE_WORLD/awk-calls")" != "$nth" ] || { echo "awk: no memory is left" >&2; exit 2; }
    fi
fi
exec /usr/bin/awk "$@"
X
chmod 0755 "$S/awk-fails/awk"
while IFS='|' read -r c nth text words; do
    complete "$c"; echo "$nth $text" >"$S/w/$c/awk-fails"
    rc=$(DROP_PATH=$S/awk-fails:$P_ROOT run_cp "$c" "$c" root)
    [ "$rc" = 3 ] && grep -qxE "I13 +unread +Not read: $words, a look that ended with exit status 2\\." "$S/out/$c.txt" \
        && grep -qx 'awk: no memory is left' "$S/out/$c.txt" \
        && ok "check-parts I13: a look that failed is unread, never an answer: $words" \
        || { bad "check-parts I13: a look that failed: $words: exit $rc"; grep -E '^I13 |^awk' "$S/out/$c.txt" | sed 's/^/      | /'; }
done <<'X'
look-list|1|print f[3], p|the labels of the loaded policy
look-has|1|p=/opt/weaver/bin/weaver-admin |the label of /opt/weaver/bin/weaver-admin
look-wants|2|p=/opt/weaver/bin/weaver-admin |the label for /opt/weaver/bin/weaver-admin in the loaded policy
look-place|1|no-label$|a label under /opt/weaver and /opt/weaver-web that is not of its place
look-conf|1|NF && $1 != "weaver_conf_t"|a label under /etc/weaver that is not weaver_conf_t
X
complete no-selinux; sed -i s/enforcing/disabled/ "$S/w/no-selinux/root/etc/selinux/config"
rm -r "$S/w/no-selinux/root/var/lib/selinux"
rc=$(run_cp no-selinux no-selinux root)
[ "$rc" = 0 ] && [ "$(status_of no-selinux I13)" = waits ] && ok "check-parts I13: with SELinux off no module is asked for" \
    || bad "check-parts I13: with SELinux off: exit $rc, $(status_of no-selinux I13)"
mutate I9 "no LLMNR drop-in is missing" 'rm root/etc/systemd/resolved.conf.d/50-weaver-appliance.conf' "systemd-resolved's LLMNR=no, in a drop-in, not resolve"
mutate I9 "a later drop-in that turns LLMNR on again is missing" 'printf "[Resolve]\nLLMNR=yes\n" >root/etc/systemd/resolved.conf.d/60-other.conf' "not yes"
mutate I9 "a drop-in in /usr that /etc does not hide, turning it on, is missing" 'mkdir -p root/usr/lib/systemd/resolved.conf.d && printf "LLMNR=resolve\n" >root/usr/lib/systemd/resolved.conf.d/90-vendor.conf' "not resolve"
mutate 2.1 "an absent machine identity, a first boot, is missing" 'rm -f root/etc/machine-id' 'the machine identity, an empty file, not absent, which makes a first boot'
mutate 2.1 "a machine identity reading uninitialized, a first boot, is missing" 'rm -f root/etc/machine-id && echo uninitialized >root/etc/machine-id' 'the machine identity, an empty file, not uninitialized, which makes a first boot'
mutate 2.1 "the build target's own identity is missing" 'rm -f root/etc/machine-id && echo 0123456789abcdef0123456789abcdef >root/etc/machine-id' 'the machine identity, an empty file, not one holding 33 bytes'
mutate 2.1 "a machine identity that is a link to an empty file is missing" ': >root/etc/machine-id.real && rm -f root/etc/machine-id && ln -s machine-id.real root/etc/machine-id' 'the machine identity, an empty file, not a link'
mutate 2.1 "a machine identity holding a newline alone is missing" 'rm -f root/etc/machine-id && echo >root/etc/machine-id' 'the machine identity, an empty file, not one holding 1 byte$'
mutate 2.1 "a machine identity of mode 0644 is missing" 'chmod 0644 root/etc/machine-id' 'the file /etc/machine-id, owned by root, mode 0444'
mutate 2.1 "a machine identity not root's is missing" 'echo "$r/etc/machine-id 1000" >>owners' 'the file /etc/machine-id, owned by root, mode 0444'
mutate 2.2 "a random seed is missing" 'touch root/var/lib/systemd/random-seed' '/var/lib/systemd/random-seed still stands'
mutate 2.3 "an SSH host key is missing" 'touch root/etc/ssh/ssh_host_ed25519_key' 'the SSH host keys, /etc/ssh/ssh_host_ed25519_key'
mutate "2.4 2.24" "an authorized key in a home is missing" 'mkdir -p root/home/x/.ssh && touch root/home/x/.ssh/authorized_keys' 'every authorized key, /home/x/.ssh/authorized_keys'
mutate 2.5 "the preparing account is missing, even not as root" 'echo "maker:x:1000:1000::/home/maker:/bin/bash" >>root/etc/passwd' 'the preparing account maker' user
mutate 2.5 "a sudo rule is missing" 'echo "maker ALL=(ALL) ALL" >root/etc/sudoers.d/maker' 'the sudo rule /etc/sudoers.d/maker'
# The starting account's sudo rule, which asks it no password (2.5).
mutate 2.5 "no rule for the starting account is missing" 'rm root/etc/sudoers.d/90-weaver' 'the file /etc/sudoers.d/90-weaver'
mutate 2.5 "the rule as a link is missing" 'mv root/etc/sudoers.d/90-weaver root/etc/r && ln -s ../r root/etc/sudoers.d/90-weaver' 'the file /etc/sudoers.d/90-weaver'
mutate 2.5 "the rule of another mode is missing" 'chmod 0640 root/etc/sudoers.d/90-weaver' 'the file /etc/sudoers.d/90-weaver, owned by root, mode 0440'
mutate 2.5 "the rule of another owner is missing" 'echo "$PWD/root/etc/sudoers.d/90-weaver 1000" >>owners' 'the file /etc/sudoers.d/90-weaver, owned by root, mode 0440'
mutate 2.5 "a rule that asks a password is missing" 'chmod 0640 root/etc/sudoers.d/90-weaver && echo "weaver ALL=(ALL) ALL" >root/etc/sudoers.d/90-weaver && chmod 0440 root/etc/sudoers.d/90-weaver' 'the starting account.s sudo rule saying "weaver ALL=\(ALL\) NOPASSWD: ALL" alone'
mutate 2.5 "a rule with a line beside is missing" 'chmod 0640 root/etc/sudoers.d/90-weaver && echo "Defaults !requiretty" >>root/etc/sudoers.d/90-weaver && chmod 0440 root/etc/sudoers.d/90-weaver' 'saying "weaver ALL=\(ALL\) NOPASSWD: ALL" alone'
mutate 2.5 "a rule visudo refuses is missing, with its words" 'touch visudo-fails' 'the starting account.s sudo rule as visudo reads it: >>> /'
mutate 2.5 "an /etc/sudoers that does not read the folder is missing" 'sed -i "/^#includedir/d" root/etc/sudoers' '/etc/sudoers ending in the include of /etc/sudoers.d'
mutate 2.5 "an /etc/sudoers with a rule after the folder's include is missing" 'echo "%wheel ALL=(ALL) ALL" >>root/etc/sudoers' '/etc/sudoers ending in the include of /etc/sudoers.d'
mutate 2.5 "an /etc/sudoers with a numeric user's rule after the include is missing" 'echo "#1000 ALL=(ALL) PASSWD: ALL" >>root/etc/sudoers' '/etc/sudoers ending in the include of /etc/sudoers.d'
mutate 2.5 "no /etc/sudoers is missing" 'rm root/etc/sudoers' '/etc/sudoers ending in the include of /etc/sudoers.d'
complete at-include; sed -i 's/^#includedir /@includedir /' "$S/w/at-include/root/etc/sudoers"; printf '\n## end\n' >>"$S/w/at-include/root/etc/sudoers"
rc=$(run_cp at-include at-include root)
[ "$rc" = 0 ] && [ "$(status_of at-include 2.5)" = ok ] && ok "check-parts 2.5: sudo's @includedir, with a comment after it, reads ok" \
    || { bad "check-parts 2.5: @includedir: exit $rc"; grep -E '^2\.5 ' "$S/out/at-include.txt" | sed 's/^/      | /'; }

# The starting account (H1, and its readings in H2 and 2.5), which the complete root holds
grep -q '^sshd -T .* -C user=weaver,' "$S/w/base/calls" && grep -q '^sshd -T .* -C user=root,' "$S/w/base/calls" \
    && ok "check-parts H2: sshd is asked for root and for the starting account" || bad "check-parts H2: sshd was not asked for both"
mutate H1 "a starting account outside wheel is missing" 'sed -i "s/^wheel:x:10:weaver$/wheel:x:10:/" root/etc/group' 'the starting account weaver, in wheel'
mutate H1 "a first password not expired is missing" 'sed -i "s/^weaver:\([^:]*\):0:/weaver:\1:20417:/" root/etc/shadow' "the starting account's password expired"
mutate H1 "an empty first password is missing" 'sed -i "s/^weaver:[^:]*:/weaver::/" root/etc/shadow' "the starting account's first password, set and not empty"
mutate H1 "root's password not locked is missing" 'sed -i "s/^root:!:/root:\$6\$x\$y:/" root/etc/shadow' "root's password locked"
mutate H1 "a starting account with no home is missing" 'rm -rf root/home/weaver' "the starting account's home, /home/weaver, its own"
mutate H1 "no starting account is missing" 'sed -i "/^weaver:/d" root/etc/passwd' 'the starting account weaver'
mutate H2 "the starting account with a password login over SSH is missing" 'sed "s/^passwordauthentication no/passwordauthentication yes/" sshd-T >sshd-T.weaver' 'sshd reading passwordauthentication no for weaver'
mutate 2.5 "a second account beside the starting account is missing" 'echo "maker:x:1001:1001::/home/maker:/bin/bash" >>root/etc/passwd' 'the preparing account maker'
mutate 2.6 "cloud-init's NetworkManager connection is missing" 'touch root/etc/NetworkManager/system-connections/cloud-init-eth0.nmconnection' "cloud-init's NetworkManager files"
mutate 2.7 "the guest agent package is missing" 'echo qemu-guest-agent-11.1.3 >>packages' 'the package qemu-guest-agent-11.1.3'
mutate 2.8 "NetworkManager's state is missing" 'touch root/var/lib/NetworkManager/secret_key' "NetworkManager's state, /var/lib/NetworkManager/secret_key"
mutate 2.9 "a connector's key is missing" 'touch root/etc/weaver-web/pairing/gate/key' 'connector files, /etc/weaver-web/pairing/gate/key'
mutate 2.10 "the walk's record is missing" 'mkdir -p root/var/lib/weaver-setup' '/var/lib/weaver-setup still stands'
mutate 2.11 "what the install left half done is missing" 'mkdir root/opt/weaver/.carry-1234' 'what the install left half done, /opt/weaver/.carry-1234'
mutate 2.24 "a key in root's SSH folder is missing" 'mkdir -p root/root/.ssh && echo key >root/root/.ssh/id_ed25519' 'nothing in /root/.ssh, but /root/.ssh/id_ed25519 stands'
mutate 2.24 "root's known_hosts is missing" 'mkdir -p root/root/.ssh && echo host >root/root/.ssh/known_hosts' 'nothing in /root/.ssh, but /root/.ssh/known_hosts stands'
mutate 2.24 "root's SSH folder as a link is missing" 'mkdir -p root/srv/keys && ln -s ../srv/keys root/root/.ssh' 'nothing in /root/.ssh, but it is a link'
mutate 2.24 "a known_hosts in another account's SSH folder is missing" 'mkdir -p root/home/weaver/.ssh && echo host >root/home/weaver/.ssh/known_hosts' 'nothing in /home/weaver/.ssh, but /home/weaver/.ssh/known_hosts stands'
mutate 2.24 "a key in the SSH folder of the accounts whose home is / is missing" 'mkdir -p root/.ssh && echo key >root/.ssh/id_ed25519' 'nothing in /.ssh, but /.ssh/id_ed25519 stands'
mutate 2.25 "gh's token in root's home is missing" 'mkdir -p root/root/.config/gh && echo token >root/root/.config/gh/hosts.yml' "nothing in /root but the skeleton, but /root/.config stands"
mutate 2.25 "root's .netrc is missing" 'echo "machine example login x" >root/root/.netrc' "nothing in /root but the skeleton, but /root/.netrc stands"
mutate 2.25 "a skeleton name in root's home that is a link is missing" 'rm -f root/root/.bashrc && ln -s ../srv/rc root/root/.bashrc' "nothing in /root but the skeleton, but /root/.bashrc stands"
mutate 2.25 "the installer's kickstart in root's home is missing" 'echo "rootpw --iscrypted x" >root/root/anaconda-ks.cfg' "nothing in /root but the skeleton, but /root/anaconda-ks.cfg stands"
mutate 2.25 "root's .bashrc changed from rootfiles' copy is missing" 'echo "S.5....T.  c /root/.bashrc" >rpm-verify' "/root/.bashrc as rootfiles laid it, but rpm reads it changed: S\.5\.\.\.\.T\.$"
mutate 2.25 "root's skeleton with rootfiles not installed is missing" 'sed -i /^rootfiles$/d packages' "/root/\.bash_logout as rootfiles laid it, but rootfiles is not installed"
mutate 2.25 "a credential in a kept home is missing" 'echo "machine example" >root/home/weaver/.netrc' "nothing in /home/weaver but copies of /etc/skel's entries, but /home/weaver/\.netrc stands"
mutate 2.25 "a skeleton file in a kept home changed from /etc/skel's is missing" 'echo "export GH_TOKEN=x" >>root/home/weaver/.bashrc' "nothing in /home/weaver but copies of /etc/skel's entries, but /home/weaver/\.bashrc stands"
mutate 2.25 "a file in a kept home's skeleton folder that /etc/skel lacks is missing" 'echo token >root/home/weaver/.config/app/token' "nothing in /home/weaver but copies of /etc/skel's entries, but /home/weaver/\.config/app/token stands"
mutate 2.25 "a named home under /home that is a link is missing" 'echo "svc:x:985:985::/home/svc:/sbin/nologin" >>root/etc/passwd && mkdir -p root/srv/svc && echo "machine example" >root/srv/svc/.netrc && ln -s ../srv/svc root/home/svc' "/home/svc a real folder directly inside /home, but it is not"
mutate 2.25 "a folder in /home that is a link no account names is missing" 'mkdir -p root/srv/old && echo token >root/srv/old/.netrc && ln -s ../srv/old root/home/old' "/home/old a real folder directly inside /home, but it is not"
mutate 2.25 "a named home spelled /home/../var is missing" 'echo "svc:x:985:985::/home/../var:/sbin/nologin" >>root/etc/passwd' "/home/\.\./var a real folder directly inside /home, but it is not"
mutate 2.25 "a named home spelled /home/. is missing" 'echo "svc:x:985:985::/home/.:/sbin/nologin" >>root/etc/passwd' "/home/\. a real folder directly inside /home, but it is not"
mutate 2.25 "a named home under /home that is a file is missing" 'echo "svc:x:985:985::/home/svc:/sbin/nologin" >>root/etc/passwd && echo x >root/home/svc' "/home/svc a real folder directly inside /home, but it is not"
mutate 2.25 "a history below a kept home's top is missing" 'mkdir -p root/home/weaver/.config && echo "ls" >root/home/weaver/.config/fish_history' "nothing in /home/weaver but copies of /etc/skel's entries, but /home/weaver/\.config/fish_history stands"
mutate 2.25 "a file in /etc/skel no package owns is missing" 'echo /etc/skel/.config/app/settings >rpm-unowned' "/etc/skel/\.config/app/settings as a package laid it, but no package owns it"
mutate 2.25 "a file in /etc/skel its package's record reads changed is missing" 'echo "S.5....T.  c /etc/skel/.bashrc" >>rpm-verify' "/etc/skel/\.bashrc as its package laid it, but rpm reads it changed: S\.5\.\.\.\.T\."
mutate 2.24 "a name in /home holding a line break is missing" 'mkdir "root/home/$(printf "old\\nuser")"' "no name in /home holding a line break"
mutate 2.24 "a key in a home no account names is missing" 'mkdir -p root/home/olduser/.ssh && echo key >root/home/olduser/.ssh/id_ed25519' 'nothing in /home/olduser/.ssh, but /home/olduser/.ssh/id_ed25519 stands'
mutate 2.24 "a key in a hidden home no account names is missing" 'mkdir -p root/home/.olduser/.ssh && echo key >root/home/.olduser/.ssh/id_ed25519' 'nothing in /home/.olduser/.ssh, but /home/.olduser/.ssh/id_ed25519 stands'
mutate 2.24 "a home that leads out of the root read is missing" 'ln -s /nonexistent-weaver-home root/home/away' 'nothing in /home/away/.ssh, but /home/away leads out of the root'
mutate 2.12 "a shell history is missing" 'touch root/root/.bash_history' 'shell histories, /root/.bash_history'
mutate 2.25 "a /root that is a link is missing" 'mv root/root root/root-real && ln -s root-real root/root' '/root a real folder, but it is a link to root-real'
mutate 2.13 "a log with lines is missing" 'echo line >root/var/log/lastlog' 'empty logs, but /var/log/lastlog holds lines'
mutate 2.13 "wtmp standing, even empty, is missing" 'touch root/var/log/wtmp' '/var/log/wtmp still stands'
mutate 2.14 "a package cache is missing" 'touch root/var/cache/libdnf5/repo.solv' 'empty package caches'
mutate 2.16 "a temporary file is missing" 'touch root/var/tmp/x' 'no temporary files, but /var/tmp/x stands'
mutate 2.17 "lastlog2's database is missing" 'mkdir -p root/var/lib/lastlog && touch root/var/lib/lastlog/lastlog2.db' '/var/lib/lastlog/lastlog2.db still stands'
mutate 2.18 "cloud-init's SSH drop-in is missing" 'touch root/etc/ssh/sshd_config.d/50-cloud-init.conf' '/etc/ssh/sshd_config.d/50-cloud-init.conf still stands'
mutate 2.19 "cloud-init's header in /etc/hosts is missing" 'echo "# The following lines are desired by cloud-init" >>root/etc/hosts' "/etc/hosts without cloud-init's header"
mutate 2.19 "a line naming the build target is missing" 'echo "127.0.0.1 builder.example builder" >>root/etc/hosts' 'and weaver-appliance, not builder.example'
mutate 2.20 "a timer stamp is missing" 'mkdir -p root/var/lib/systemd/timers && touch root/var/lib/systemd/timers/stamp-fstrim.timer' 'no timer stamps, but /var/lib/systemd/timers/stamp-fstrim.timer stands'
mutate 2.20 "chrony's drift is missing" 'mkdir -p root/var/lib/chrony && echo 1.0 >root/var/lib/chrony/drift' '/var/lib/chrony/drift still stands'
mutate 2.21 "a connection file not cloud-init's is missing" 'touch root/etc/NetworkManager/system-connections/eth0.nmconnection' 'no connection file, but /etc/NetworkManager/system-connections/eth0.nmconnection stands'
for f in passwd shadow group gshadow subuid subgid; do
    mutate 2.22 "a backup of the account files, /etc/$f-, is missing" "echo maker >root/etc/$f-" "/etc/$f- still stands"
done
mutate 2.22 "finish-copy's record is missing" 'mkdir -p root/var/lib/weaver-finish' '/var/lib/weaver-finish still stands'
complete hc; printf '%s\n' '127.0.0.1 localhost # builder, a comment' '# 127.0.0.1 builder' >>"$S/w/hc/root/etc/hosts"
rc=$(run_cp hc hosts-comment root)
[ "$(status_of hosts-comment 2.19)" = ok ] && ok "check-parts 2.19: a name inside a comment of /etc/hosts is not read as a machine's" \
    || { bad "check-parts 2.19: a comment's name was read"; grep -E '^2\.19 ' "$S/out/hosts-comment.txt" | sed 's/^/      | /'; }

complete waits; sed -i 's/^WALK_RUNNER=root/WALK_RUNNER=/' "$S/w/waits/root/opt/weaver-appliance/libexec/weaver-setup/settings"
rc=$(run_cp waits waits root)
[ "$rc" = 0 ] && [ "$(status_of waits G2)" = waits ] && ok "check-parts G2: an empty setting waits for the operator, and is not missing" \
    || bad "check-parts G2: an empty setting: exit $rc, $(grep '^G2 ' "$S/out/waits.txt")"
rc=$(env -i PATH="$P_USER" MAKE_ROOT="$S/nowhere" bash "$MAKE/check-parts" >"$S/out/noroot.txt" 2>&1; echo $?)
[ "$rc" = 2 ] && grep -q 'MAKE_ROOT names .*nowhere, which is not a folder' "$S/out/noroot.txt" && ok "check-parts: a root that is not a folder cannot be read, exit 2" \
    || bad "check-parts: a missing root: exit $rc"
if grep -hE '^([A-I][0-9]*|2\.[0-9]+) ' "$S"/out/*.txt | grep -q ';'; then bad "check-parts: a printed line holds a semicolon"; else ok "check-parts: no printed line holds a semicolon"; fi

# ---------------------------------------------------------------- seal
V=6.0 WA=1111111111111111111111111111111111111111 WW=abcdefabcdefabcdefabcdefabcdefabcdefabcd
complete s1
rc=$(run_seal s1 seal-noargs root)
[ "$rc" = 2 ] && grep -q '^Use: seal VERSION' "$S/out/seal-noargs.txt" && ok "seal: without its three arguments it says how it is used, exit 2" || bad "seal: no arguments: exit $rc"
rc=$(run_seal s1 seal-badversion root six "$WA" "$WW")
[ "$rc" = 2 ] && grep -q '^The version must be two numbers' "$S/out/seal-badversion.txt" && ok "seal: a version that is not two numbers is refused, exit 2" || bad "seal: version six: exit $rc"
rc=$(run_seal s1 seal-badwa root "$V" 1234567 "$WW")
[ "$rc" = 2 ] && grep -q '^The WeaverAgent commit must be' "$S/out/seal-badwa.txt" && ok "seal: a short WeaverAgent commit is refused, exit 2" || bad "seal: short commit: exit $rc"
rc=$(run_seal s1 seal-badww root "$V" "$WA" "${WW^^}")
[ "$rc" = 2 ] && grep -q '^The WeaverWeb commit must be' "$S/out/seal-badww.txt" && ok "seal: a WeaverWeb commit not in lowercase hex is refused, exit 2" || bad "seal: upper-case commit: exit $rc"
complete s1u
rc=$(run_seal s1u seal-user user "$V" "$WA" "$WW")
[ "$rc" = 1 ] && grep -q 'Seal runs only as root' "$S/out/seal-user.txt" && [ "$(cat "$S/w/s1u/root/etc/weaver-appliance/stamp")" = "appliance.version = 6.0" ] \
    && ok "seal: not as root it refuses, and touches nothing" || bad "seal: not as root: exit $rc"

complete s2; touch "$S/w/s2/root/var/tmp/x"; listing "$S/w/s2/root" >"$S/before-s2"
rc=$(run_seal s2 seal-list2 root "$V" "$WA" "$WW")
listing "$S/w/s2/root" >"$S/after-s2"
[ "$rc" = 1 ] && grep -q '^These items of list 2 are not done:\|items of list 2 are not done' "$S/out/seal-list2.txt" && grep -q '^  2\.16 ' "$S/out/seal-list2.txt" \
    && cmp -s "$S/before-s2" "$S/after-s2" && ok "seal: an item of list 2 not done refuses, names it, and writes nothing" \
    || { bad "seal: list 2 not done: exit $rc"; sed 's/^/      | /' "$S/out/seal-list2.txt"; }

mkdir -p "$S/kit-nolist"; cp "$MAKE/seal" "$S/kit-nolist/"; printf '#!/bin/bash\necho "A1    ok"\n' >"$S/kit-nolist/check-parts"
complete s3
rc=$(SEAL_KIT=$S/kit-nolist run_seal s3 seal-nolist root "$V" "$WA" "$WW")
[ "$rc" = 1 ] && grep -q 'check-parts gave no line for list 2' "$S/out/seal-nolist.txt" && ok "seal: a check-parts that gives no line for list 2 refuses" || bad "seal: no list 2 lines: exit $rc"
mkdir -p "$S/kit-stopped"; cp "$MAKE/seal" "$S/kit-stopped/"
printf '#!/bin/bash\necho "2.1   ok"\necho "check-parts: line 9: stat: command not found"\nexit 2\n' >"$S/kit-stopped/check-parts"
complete s3b; listing "$S/w/s3b/root" >"$S/s3b-before"
rc=$(SEAL_KIT=$S/kit-stopped run_seal s3b seal-stopped root "$V" "$WA" "$WW")
listing "$S/w/s3b/root" >"$S/s3b-after"
[ "$rc" = 1 ] && grep -q '^Not sealed\. check-parts did not run to its end: check-parts: line 9: stat: command not found$' "$S/out/seal-stopped.txt" && cmp -s "$S/s3b-before" "$S/s3b-after" \
    && ok "seal: a check-parts that stops after one line of list 2 refuses, with what it said, and writes nothing" || { bad "seal: a check-parts that stopped: exit $rc"; sed 's/^/      | /' "$S/out/seal-stopped.txt"; }

complete s4; chmod 0000 "$S/w/s4/root/opt/weaver/bin/worker"
rc=$(run_seal s4 seal-digest root "$V" "$WA" "$WW")
[ "$rc" = 1 ] && grep -q 'A digest for the stamp could not be read' "$S/out/seal-digest.txt" && [ "$(cat "$S/w/s4/root/etc/weaver-appliance/stamp")" = "appliance.version = 6.0" ] \
    && ok "seal: a binary whose digest cannot be read refuses before the stamp" || { bad "seal: unreadable binary: exit $rc"; sed 's/^/      | /' "$S/out/seal-digest.txt"; }
chmod 0755 "$S/w/s4/root/opt/weaver/bin/worker"

complete s5; chmod 0555 "$S/w/s5/root/etc/weaver-appliance"
rc=$(run_seal s5 seal-stampfails root "$V" "$WA" "$WW")
chmod 0755 "$S/w/s5/root/etc/weaver-appliance"
[ "$rc" = 1 ] && grep -q 'The stamp could not be written' "$S/out/seal-stampfails.txt" && [ ! -e "$S/w/s5/root/etc/weaver-appliance/stamp.part" ] \
    && ok "seal: a stamp that cannot be written refuses, and leaves no part" || { bad "seal: stamp not writable: exit $rc"; sed 's/^/      | /' "$S/out/seal-stampfails.txt"; }

complete s6; printf 'secret\n' >"$S/w/s6/root/usr/bin/closed"; chmod 0000 "$S/w/s6/root/usr/bin/closed"
rc=$(run_seal s6 seal-manifestfails root "$V" "$WA" "$WW")
chmod 0644 "$S/w/s6/root/usr/bin/closed"
[ "$rc" = 1 ] && grep -q 'The MANIFEST could not be written whole, so the stamp is removed too' "$S/out/seal-manifestfails.txt" \
    && [ ! -e "$S/w/s6/root/etc/weaver-appliance/stamp" ] && [ ! -e "$S/w/s6/root/etc/weaver-appliance/MANIFEST.part" ] \
    && ok "seal: a MANIFEST that cannot be written whole takes the stamp with it" || { bad "seal: MANIFEST not written: exit $rc"; sed 's/^/      | /' "$S/out/seal-manifestfails.txt"; }

complete s7; r7=$S/w/s7/root
rc=$(run_seal s7 seal-pass root "$V" "$WA" "$WW")
if [ "$rc" = 0 ] && grep -q '^Sealed: version 6.0, MANIFEST sha256 [0-9a-f]\{64\}\.$' "$S/out/seal-pass.txt"; then ok "seal: a complete root is sealed"
else bad "seal: a complete root: exit $rc"; sed 's/^/      | /' "$S/out/seal-pass.txt"; fi
got=$(python3 -I - "$ROOT/tests/fixtures/weaver-survey" "$r7" <<'PY'
import importlib.machinery, importlib.util, json, sys
sys.dont_write_bytecode = True
loader = importlib.machinery.SourceFileLoader("weaver_survey", sys.argv[1])
spec = importlib.util.spec_from_loader("weaver_survey", loader)
m = importlib.util.module_from_spec(spec); loader.exec_module(m)
print(json.dumps(m.image(sys.argv[2]), sort_keys=True))
PY
)
want="{\"manifest_sha256\": \"$(sha256sum "$r7/etc/weaver-appliance/MANIFEST" | cut -c1-64)\", \"version\": \"6.0\"}"
[ "$got" = "$want" ] && ok "seal: the survey's own image reader takes what seal wrote" || bad "seal: the survey's image reader gives $got"
st=$r7/etc/weaver-appliance/stamp
keys=$(sed -n 's/ = .*//p' "$st" | tr '\n' ' ')
mid=$(sed '1d;$d' "$st" | sed 's/ = .*//')
[ "$(head -n 1 "$st" | cut -d' ' -f1-2)" = "sealed =" ] && [ "$(tail -n 1 "$st" | cut -d' ' -f1)" = manifest.scope ] \
    && [ "$mid" = "$(LC_ALL=C sort <<<"$mid")" ] && grep -qx "weaveragent.commit = $WA" "$st" && grep -qx "weaverweb.commit = $WW" "$st" \
    && grep -qx "sha256./opt/weaver-web/bin/gate-con = $(sha256sum "$r7/opt/weaver-web/bin/gate-con" | cut -c1-64)" "$st" \
    && ok "seal: the stamp holds sealed first, its records sorted, the two commits and the binaries' digests, and manifest.scope last" \
    || { bad "seal: the stamp's form: $keys"; sed 's/^/      | /' "$st"; }
mf=$r7/etc/weaver-appliance/MANIFEST
mark='# links: path TAB target, C-locale order'
files=$(awk -v m="$mark" '$0 == m { exit } 1' "$mf"); links=$(awk -v m="$mark" '$0 == m { l = 1; next } l' "$mf")
[ "$(grep -cxF -- "$mark" "$mf")" = 1 ] && ! grep -qvE '^\\?[0-9a-f]{64}  /' <<<"$files" && ! awk -F '\t' 'NF != 2' <<<"$links" | grep -q . \
    && [ "$files" = "$(LC_ALL=C sort <<<"$files" | LC_ALL=C sort -k2)" ] \
    && grep -qx "$(sha256sum "$st" | cut -c1-64)  /etc/weaver-appliance/stamp" <<<"$files" \
    && grep -qxF "$(printf '/usr/sbin\tbin')" <<<"$links" \
    && ! grep -q '  /etc/weaver-appliance/MANIFEST$' <<<"$files" && ! grep -q '  /boot/grub2/grubenv$' <<<"$files" \
    && grep -q '  /boot/vmlinuz-stand-in$' <<<"$files" && ! grep -q "$S" "$mf" \
    && ok "seal: the MANIFEST holds each file as the machine names it, the stamp among them, then the marker once and the links, less itself and grubenv" \
    || { bad "seal: the MANIFEST's form"; head -n 5 "$mf" | sed 's/^/      | /'; }
# every file line checks against the root, read under the root
if (cd "$r7" && sed 's|  /|  ./|' <<<"$files" | sha256sum -c --quiet - >/dev/null 2>&1); then ok "seal: every file line checks with sha256sum under the root"
else bad "seal: a file line does not check"; fi

cp -p "$st" "$S/stamp-1"; cp -p "$mf" "$S/manifest-1"; i1=$(stat -c '%i %Y' "$st" "$mf")
sleep 1
rc=$(run_seal s7 seal-again root "$V" "$WA" "$WW")
[ "$rc" = 0 ] && cmp -s "$st" "$S/stamp-1" && cmp -s "$mf" "$S/manifest-1" && [ "$(stat -c '%i %Y' "$st" "$mf")" = "$i1" ] \
    && grep -q 'The stamp already says this' "$S/out/seal-again.txt" && grep -q 'The MANIFEST already says this' "$S/out/seal-again.txt" \
    && ok "seal: a second run where nothing changed changes neither file" || { bad "seal: a second run: exit $rc"; sed 's/^/      | /' "$S/out/seal-again.txt"; }
echo "# changed" >>"$r7/etc/shells"
rc=$(run_seal s7 seal-changed root "$V" "$WA" "$WW")
[ "$rc" = 0 ] && cmp -s "$st" "$S/stamp-1" && ! cmp -s "$mf" "$S/manifest-1" \
    && ok "seal: after a change in /etc, a run writes the MANIFEST again and leaves the stamp" || bad "seal: after a change: exit $rc"
rc=$(run_seal s7 seal-newversion root 6.1 "$WA" "$WW")
[ "$rc" = 0 ] && grep -qx 'appliance.version = 6.1' "$st" && ! cmp -s "$st" "$S/stamp-1" \
    && ok "seal: a new version writes the stamp again" || bad "seal: a new version: exit $rc"

# Two runs on one root. A stand-in mv runs a second seal of the same root, of another
# version, as the first puts the file AT in place, so the two overlap with no timing. The
# second is refused and changes nothing, and the first seals what it says.
# race WORLD AT
race() {
    local w=$S/w/$1 p rc
    complete "$1"; p=$(path_without root mv)
    cat >"$p/mv" <<EOF
#!/bin/bash
# stand-in mv: before the move that puts $2 in place, once, a second seal of the root
last=\${@: -1}
if [ "\${last##*/}" = "$2" ] && [ ! -e "\$MAKE_WORLD/second.rc" ]; then
    : >"\$MAKE_WORLD/second.rc"
    find "\$MAKE_ROOT" -printf '%p %i %s %T@\n' | LC_ALL=C sort >"\$MAKE_WORLD/second.before"
    bash "$MAKE/seal" 6.1 $WA $WW >"\$MAKE_WORLD/second.txt" 2>&1
    echo \$? >"\$MAKE_WORLD/second.rc"
    find "\$MAKE_ROOT" -printf '%p %i %s %T@\n' | LC_ALL=C sort >"\$MAKE_WORLD/second.after"
fi
exec /usr/bin/mv "\$@"
EOF
    chmod 0755 "$p/mv"
    rc=$(DROP_PATH=$p run_seal "$1" "seal-$1" root "$V" "$WA" "$WW")
    if [ "$rc" = 0 ] && [ "$(cat "$w/second.rc" 2>/dev/null)" = 1 ] \
        && [ "$(cat "$w/second.txt")" = "Not sealed. Another run of seal is sealing this machine." ] \
        && cmp -s "$w/second.before" "$w/second.after" \
        && grep -qx "appliance.version = $V" "$w/root/etc/weaver-appliance/stamp" \
        && grep -qx "$(sha256sum <"$w/root/etc/weaver-appliance/stamp" | cut -c1-64)  /etc/weaver-appliance/stamp" "$w/root/etc/weaver-appliance/MANIFEST"; then
        ok "seal: a second run during the first, as the $2 is put in place, is refused and changes nothing"
    else
        bad "seal: a second run during the first, at the $2: exit $rc, the second $(cat "$w/second.rc" 2>/dev/null)"
        sed 's/^/      | /' "$w/second.txt" "$S/out/seal-$1.txt"
    fi
}
race l1 stamp
race l2 MANIFEST

# ---------------------------------------------------------------- the last step
running f0
rc=$(run_cp f0 last-user)
rc2=$(run_cp f0 last-root root)
[ "$rc" = 0 ] && [ "$rc2" = 0 ] && all_status last-user last 2.2 2.13 2.16 && all_status last-root last 2.2 2.13 2.16 \
    && grep -q '^2\.2   last     make/finish does this at the power-off$' "$S/out/last-root.txt" \
    && ok "check-parts, on the running machine: 2.2's random seed, 2.13 and 2.16 read last, root or not, and nothing is missing" \
    || { bad "check-parts last: exits $rc and $rc2"; grep -E '^(2\.2|2\.13|2\.16) ' "$S/out/last-root.txt" | sed 's/^/      | /'; }
grep -q "^ss -H -lnut sport = :5355$" "$S/w/f0/calls" && [ "$(status_of last-root I9)" = ok ] && ! grep -q '^ss ' "$S/w/base/calls" \
    && ok "check-parts I9: ss is asked on the running machine alone, and nothing listening on 5355 passes" || bad "check-parts I9: ss on the running machine"
running f9; printf 'udp   UNCONN 0      0      0.0.0.0:5355 0.0.0.0:*\n' >"$S/w/f9/listening"
rc=$(run_cp f9 listen-5355 root)
[ "$(status_of listen-5355 I9)" = missing ] && grep -q '^I9 .*nothing listening on port 5355, while ss reads: udp UNCONN 0 0 0.0.0.0:5355' "$S/out/listen-5355.txt" \
    && ok "check-parts I9: a listener on 5355 on the running machine is missing, with what ss read" || bad "check-parts I9: a listener on 5355: $(grep '^I9 ' "$S/out/listen-5355.txt")"
grep -q '^I11   ok       both enabled and active$' "$S/out/last-root.txt" && grep -qxF 'systemctl is-active -- weaver-admin.service' "$S/w/f0/calls" \
    && ! grep -qF 'is-active -- weaver-admin' "$S/w/base/calls" \
    && grep -q '^I11   ok       both enabled\. Whether they are active is read on the running machine alone$' "$S/out/complete-root.txt" \
    && ok "check-parts I11: on the running machine both units are read active, and on another root active is not asked" \
    || { bad "check-parts I11: active on the running machine"; grep -E '^I11 ' "$S/out/last-root.txt" "$S/out/complete-root.txt" | sed 's/^/      | /'; }
running i11; echo weaver-admin.service >"$S/w/i11/inactive"
rc=$(run_cp i11 i11-inactive root)
[ "$rc" = 1 ] && [ "$(status_of i11-inactive I11)" = missing ] && grep -q '^I11 .*weaver-admin\.service active, not inactive$' "$S/out/i11-inactive.txt" \
    && ok "check-parts I11: a unit not active on the running machine is missing, with the state systemctl read" \
    || { bad "check-parts I11: an inactive unit: exit $rc"; grep -E '^I11 ' "$S/out/i11-inactive.txt" | sed 's/^/      | /'; }
complete i11-shape; printf '# a later set changed its socket unit\n' >>"$S/w/i11-shape/root/etc/systemd/system/weaver-admin.socket"
rc=$(run_cp i11-shape i11-shape root)
[ "$(status_of i11-shape I11)" = ok ] \
    && ok "check-parts I11: units of another set's text pass, since the kit pins no set" \
    || { bad "check-parts I11: another set's text"; grep -E '^I11 ' "$S/out/i11-shape.txt" | sed 's/^/      | /'; }
rm -f "$S/w/f0/running"
rc=$(run_cp f0 last-other root)
[ "$rc" = 1 ] && all_status last-other missing 2.2 2.13 2.16 \
    && ok "check-parts, under another root: the same three are checked, and read missing" || bad "check-parts last under another root: exit $rc"
running f1; touch "$S/w/f1/root/var/lib/systemd/credential.secret"
rc=$(run_cp f1 last-credential root)
[ "$rc" = 1 ] && [ "$(status_of last-credential 2.2)" = missing ] && grep -q '^2\.2 .*/var/lib/systemd/credential.secret still stands' "$S/out/last-credential.txt" \
    && ok "check-parts, on the running machine: 2.2's credential secret is still checked" || bad "check-parts last: the credential secret: exit $rc"

running f2
rc=$(run_seal f2 seal-running root "$V" "$WA" "$WW")
[ "$rc" = 0 ] && ok "seal: the lines that read last do not hold it" || { bad "seal: on the running machine: exit $rc"; sed 's/^/      | /' "$S/out/seal-running.txt"; }
r2=$S/w/f2/root
scope() { (cd "$1" && find usr etc opt boot -printf '%p %y %m %s %l\n' | LC_ALL=C sort; find usr etc opt boot -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum); }
scope "$r2" >"$S/scope-before"
rc=$(run_finish f2 finish-pass root)
if [ "$rc" = 0 ] && [ "$(grep -c '^systemctl poweroff$' "$S/w/f2/calls")" = 1 ] && grep -q 'Powering off\.$' "$S/out/finish-pass.txt"; then
    ok "finish: on a sealed running machine it does the three, then powers off with one call"
else bad "finish: a sealed running machine: exit $rc"; sed 's/^/      | /' "$S/out/finish-pass.txt"; fi
mf2=$r2/etc/weaver-appliance/MANIFEST
if (cd "$r2" && awk -v m="$mark" '$0 == m { exit } 1' "$mf2" | sed 's|  /|  ./|' | sha256sum -c --quiet - >/dev/null 2>&1) && scope "$r2" | cmp -s - "$S/scope-before"; then
    ok "finish: after it, every file line of the MANIFEST still checks, and nothing in its scope changed"
else bad "finish: something in the MANIFEST's scope changed"; fi
[ -z "$(find "$r2/var/log/journal" -mindepth 1 2>/dev/null)" ] && [ ! -e "$r2/var/log/messages.1" ] && [ -e "$r2/var/log/messages" ] \
    && ok "finish: the journal's files and the rotated logs are removed, the other logs emptied and kept" || bad "finish: the journal or a rotated log stands"
rm -f "$S/w/f2/running"
rc=$(run_cp f2 after-finish root)
[ "$rc" = 0 ] && all_status after-finish ok 2.2 2.13 2.16 \
    && ok "finish: after the power-off, check-parts under the root reads ok on 2.2, 2.13 and 2.16" \
    || { bad "finish: after the power-off: exit $rc"; grep -E '^(2\.2|2\.13|2\.16) ' "$S/out/after-finish.txt" | sed 's/^/      | /'; }

# finish_refuses WORLD CASE WHO RC REGEX DESC [ARGS...]: finish refuses, and powers nothing off
finish_refuses() {
    local w=$1 c=$2 who=$3 want=$4 rx=$5 d=$6 rc; shift 6
    rc=$(run_finish "$w" "$c" "$who" "$@")
    if [ "$rc" = "$want" ] && grep -qE -- "$rx" "$S/out/$c.txt" && ! grep -q '^systemctl poweroff$' "$S/w/$w/calls"; then ok "finish: $d"
    else bad "finish: $d: exit $rc"; sed 's/^/      | /' "$S/out/$c.txt"; fi
}
running f3; sh_seal() { run_seal "$1" "seal-$1" root "$V" "$WA" "$WW" >/dev/null; }
sh_seal f3
finish_refuses f3 finish-arg root 2 '^Use: finish, with no argument\.$' "an argument is refused, exit 2" now
finish_refuses f3 finish-user user 1 'Finish runs only as root' "not as root it refuses"
rm -f "$S/w/f3/running"
finish_refuses f3 finish-other root 1 'acts on the running machine, and MAKE_ROOT names another root' "under another root it refuses"
running f4; rm "$S/w/f4/root/etc/weaver-appliance/stamp"
finish_refuses f4 finish-nostamp root 1 '^Not finished\. There is no stamp\.$' "without the stamp it refuses"
running f5; sh_seal f5; rm "$S/w/f5/root/etc/weaver-appliance/MANIFEST"
finish_refuses f5 finish-nomanifest root 1 '^Not finished\. There is no MANIFEST\.$' "without the MANIFEST it refuses"
running f6; sh_seal f6; echo fedora >"$S/w/f6/root/etc/hostname"
finish_refuses f6 finish-missing root 1 '^  I5 ' "a part check-parts reads missing refuses, naming it"
mkdir -p "$S/kit-nocheck"; cp "$MAKE/finish" "$S/kit-nocheck/"; printf '#!/bin/bash\necho "A1    ok"\necho "check-parts: line 9: stat: command not found"\nexit 2\n' >"$S/kit-nocheck/check-parts"
running f7; sh_seal f7
rc=$(FINISH_KIT=$S/kit-nocheck run_finish f7 finish-nocheck root)
[ "$rc" = 1 ] && grep -q '^Not finished\. check-parts did not run to its end: check-parts: line 9: stat: command not found$' "$S/out/finish-nocheck.txt" && ! grep -q '^systemctl poweroff$' "$S/w/f7/calls" \
    && ok "finish: a check-parts that does not run to its end refuses, with what it said" || bad "finish: check-parts did not finish: exit $rc"
# What check-parts said beside its parts is not dropped where a part holds the run.
mkdir -p "$S/kit-beside"; cp "$MAKE/finish" "$MAKE/seal" "$MAKE/finish-copy" "$S/kit-beside/"
cat >"$S/kit-beside/check-parts" <<'X'
#!/bin/bash
echo "Reading the machine under /."
echo "  check-parts: line 9: cannot make a temporary file" >&2
echo "I13   $(cat "$MAKE_WORLD/beside")  a label"
echo "2.1   $(cat "$MAKE_WORLD/beside")  the machine identity"
echo "2 missing, 0 not run, 0 unread, 0 last."
exit 1
X
# says_beside SCRIPT OUT RC: the line stands once under its own head, and no part's line there
says_beside() {
    [ "$3" = 1 ] && [ "$(grep -A9 '^check-parts also said:$' "$S/out/$2.txt" | grep '^  ')" = "  check-parts: line 9: cannot make a temporary file" ] \
        && ok "$1: what check-parts said beside a part that is $(cat "$S/w/fx/beside") stands in the refusal" \
        || { bad "$1: what check-parts said beside a part: exit $3"; sed 's/^/      | /' "$S/out/$2.txt"; }
}
running fx; sh_seal fx
for is in missing unread; do
    echo "$is" >"$S/w/fx/beside"
    rc=$(FINISH_KIT=$S/kit-beside run_finish fx "finish-beside-$is" root); says_beside finish "finish-beside-$is" "$rc"
    rc=$(SEAL_KIT=$S/kit-beside run_seal fx "seal-beside-$is" root "$V" "$WA" "$WW"); says_beside seal "seal-beside-$is" "$rc"
done
running fa; sh_seal fa; touch "$S/w/fa/auditctl-fails"
finish_refuses fa finish-audit root 1 '^Not finished\. auditctl did not stop auditd: Error sending stop signal to auditd: Permission denied$' "an auditd that does not stop refuses, with auditctl's words"
grep -q '^journalctl ' "$S/w/fa/calls" && bad "  finish: the journal was touched after auditd did not stop" || ok "  before any log is emptied"
running fm; echo "a file of the scope" >"$S/w/fm/root/etc/weaver-note"; sh_seal fm; echo "# changed after the seal" >>"$S/w/fm/root/etc/weaver-note"
finish_refuses fm finish-manifest root 1 '^  /etc/weaver-note \(its contents changed\)$' "a file changed after the seal refuses, naming it, before anything changes"
grep -q '^Not finished\. The machine is not as its MANIFEST says:$' "$S/out/finish-manifest.txt" && ! grep -q 'systemd-random-seed' "$S/w/fm/calls" \
    && [ -e "$S/w/fm/root/var/lib/systemd/random-seed" ] && ok "  and the seed, the logs and the services are left as they stand" || bad "  finish: something changed after the MANIFEST did not hold"
# A name sha256sum escapes: a carriage return reads as \r, a backslash then r as \\r, and
# finish decodes each to its own file.
running fc; printf 'carried\n' >"$S/w/fc/root/etc/weaver-cr$(printf '\r')x"; sh_seal fc
rc=$(run_finish fc finish-cr root)
[ "$rc" = 0 ] && ! grep -q 'not as its MANIFEST says' "$S/out/finish-cr.txt" \
    && ok "finish: a file whose name holds a carriage return still checks against the MANIFEST" \
    || { bad "finish: a carriage return in a name: exit $rc"; sed 's/^/      | /' "$S/out/finish-cr.txt" | cat -v; }
running fb; printf 'one\n' >"$S/w/fb/root/etc/weaver-cr$(printf '\r')x"; printf 'two\n' >"$S/w/fb/root/etc/weaver-cr\\rx"; sh_seal fb
echo "# changed after the seal" >>"$S/w/fb/root/etc/weaver-cr\\rx"
finish_refuses fb finish-backslash-r root 1 '^  /etc/weaver-cr\\rx \(its contents changed\)$' "a backslash then r in a name is that name, not a carriage return"
[ "$(grep -c 'its contents changed' "$S/out/finish-backslash-r.txt")" = 1 ] && ok "  and the file with the carriage return still checks" || bad "  finish: the carriage return's file was read as changed"
running fs; sh_seal fs; touch "$S/w/fs/seed-stop-fails"
finish_refuses fs finish-seed root 1 '^Not finished\. systemd-random-seed did not stop: Job for systemd-random-seed\.service canceled\.$' "a random seed service that does not stop refuses, with systemctl's words"
grep -q '^auditctl ' "$S/w/fs/calls" && bad "  finish: auditd was stopped after the seed's service did not stop" || ok "  before auditd is stopped or any log is emptied"
running fj; sh_seal fj; touch "$S/w/fj/relinquish-fails"
finish_refuses fj finish-relinquish root 1 '^Not finished\. journalctl --relinquish-var did not move the journal to /run: Failed to relinquish /var: Connection timed out$' \
    "a journal that does not move to /run refuses, with journalctl's words"
[ -s "$S/w/fj/root/var/log/journal/m/system.journal" ] && ok "  and the journal's files are not removed" || bad "  finish: the journal's files were removed though journald did not move"
running fl; sh_seal fl; touch "$S/w/fl/log-held"
finish_refuses fl finish-unscanned root 1 '^  /var/log, which find could not read whole$' "a log folder find cannot read whole stands, never read as empty"
chmod 0755 "$S/w/fl/root/var/log/held"
running f8; sh_seal f8; chmod 0555 "$S/w/f8/root/var/tmp/systemd-private-x"
finish_refuses f8 finish-stands root 1 '^Not powered off\. These still stand:$' "a removal that did not take leaves the machine on, naming what stands"
chmod 0755 "$S/w/f8/root/var/tmp/systemd-private-x"
running f9; sh_seal f9
DROP_PATH=$(path_without root rpm) finish_refuses f9 finish-unread root 1 \
    '^Not finished\. check-parts could not read these parts:$' \
    "with no rpm it refuses, naming what check-parts could not read, and powers nothing off"
grep -q '^  2\.6 *unread ' "$S/out/finish-unread.txt" && ok "finish: the refusal names each unread line" || bad "finish: the unread lines are not named"
running f10; listing "$S/w/f10/root" >"$S/f10-before"
rc=$(DROP_PATH=$(path_without root rpm) run_seal f10 seal-unread root "$V" "$WA" "$WW")
listing "$S/w/f10/root" >"$S/f10-after"
[ "$rc" = 1 ] && grep -q '^Not sealed\. check-parts could not read these items of list 2:$' "$S/out/seal-unread.txt" \
    && grep -q '^  2\.6 *unread ' "$S/out/seal-unread.txt" && grep -q '^  2\.7 *unread ' "$S/out/seal-unread.txt" \
    && cmp -s "$S/f10-before" "$S/f10-after" \
    && ok "seal: with no rpm, 2.6 and 2.7 read unread and hold it in their own words, and the root is unchanged" \
    || { bad "seal: with no rpm: exit $rc"; sed 's/^/      | /' "$S/out/seal-unread.txt"; }

# ---------------------------------------------------------------- finish-copy
# copy NAME: a running copy of the build target, as the build target stands when steps 1 to
# 14 are laid: the preparing account maker, with its key, history and sudo rule, no
# starting account, no stamp or MANIFEST, and every item a copy carries from the build
# target. NetworkManager and chronyd run, and every timer is armed. maker is in adm, wheel
# and systemd-journal, and has a mail spool, and the account files' backups name it, as on
# the build target. Its login's two sessions end after two polls and five, and one poll of
# a process is left.
copy() {
    local w r f
    running "$1"; w=$S/w/$1; r=$w/root
    sed -i '/^weaver:/d' "$r/etc/passwd" "$r/etc/shadow"
    sed -i '/^weaver:x:1000:$/d; s/^wheel:x:10:weaver$/wheel:x:10:maker/' "$r/etc/group"
    printf '%s\n' 'adm:x:4:maker' 'systemd-journal:x:190:maker' >>"$r/etc/group"
    rm -rf "$r/home/weaver"; sed -i '\|/home/weaver |d' "$w/owners"
    rm -f "$r/etc/weaver-appliance/stamp" "$r/etc/weaver-appliance/MANIFEST"
    sed -i 's/^sshd.service disabled$/sshd.service enabled/' "$w/units"
    echo "maker:x:1000:1000:Maker:/home/maker:/bin/bash" >>"$r/etc/passwd"; echo "maker:x:1000:" >>"$r/etc/group"
    sed -i 's/^root:!:/root:$6$built$hash:/' "$r/etc/shadow"; echo 'maker:$6$m$h:20417:0:99999:7:::' >>"$r/etc/shadow"
    mkdir -p "$r/home/maker/.ssh"; echo key >"$r/home/maker/.ssh/authorized_keys"; echo ls >"$r/home/maker/.bash_history"
    echo "$r/home/maker 1000" >>"$w/owners"
    mkdir -p "$r/var/spool/mail"; : >"$r/var/spool/mail/maker"
    for f in passwd shadow group; do cp -p "$r/etc/$f" "$r/etc/$f-"; done
    echo 'maker:!::' >"$r/etc/gshadow-"; echo 'maker:524288:65536' >"$r/etc/subuid-"; echo 'maker:524288:65536' >"$r/etc/subgid-"
    rm -f "$r/etc/sudoers.d/90-weaver"; echo "maker ALL=(ALL) NOPASSWD:ALL" >"$r/etc/sudoers.d/90-cloud-init-users"
    rm -f "$r/etc/machine-id"; echo 0123456789abcdef0123456789abcdef >"$r/etc/machine-id"
    touch "$r/var/lib/systemd/credential.secret" "$r/etc/ssh/ssh_host_ed25519_key" "$r/etc/ssh/ssh_host_ed25519_key.pub"
    echo key >"$r/var/lib/NetworkManager/secret_key"
    mkdir -p "$r/etc/cloud" "$r/var/lib/cloud/instance"; echo cfg >"$r/etc/cloud/cloud.cfg"
    echo conn >"$r/etc/NetworkManager/system-connections/cloud-init-eth0.nmconnection"
    echo conn >"$r/etc/NetworkManager/system-connections/eth1.nmconnection"
    echo conf >"$r/etc/NetworkManager/conf.d/99-cloud-init.conf"
    mkdir -p "$r/var/lib/lastlog" "$r/var/lib/systemd/timers" "$r/var/lib/chrony" "$r/dev"
    echo db >"$r/var/lib/lastlog/lastlog2.db"
    echo "PasswordAuthentication no" >"$r/etc/ssh/sshd_config.d/50-cloud-init.conf"
    printf '%s\n' "# Your system has configured 'manage_etc_hosts' as True." '# As a result, if you wish for changes to this file to persist' \
        '#' '# The following lines are desired by cloud-init' '127.0.0.1 builder.example builder' '::1 builder.example builder' \
        '127.0.0.1 localhost.localdomain localhost' '::1 localhost6.localdomain6 localhost6' >"$r/etc/hosts"
    touch "$r/var/lib/systemd/timers/stamp-fstrim.timer"; echo 1.0 >"$r/var/lib/chrony/drift"
    echo "sudo -i" >"$r/root/.bash_history"; touch "$r/var/cache/libdnf5/repo.solv"
    # a key outside the preparing account's home, which userdel does not take: H3 reads
    # root's authorized_keys alone, and 2.4 every authorized_keys* file
    mkdir -p "$r/root/.ssh"; echo key >"$r/root/.ssh/authorized_keys2"
    # a key made on the build target, and the hosts it reached (2.24)
    echo private >"$r/root/.ssh/id_ed25519"; echo "build.example ssh-ed25519 AAAA" >"$r/root/.ssh/known_hosts"
    # a credential root kept on the build target, and a known_hosts in the SSH folder of
    # the accounts whose home is / (2.24 and 2.25)
    mkdir -p "$r/root/.config/gh" "$r/.ssh"; echo token >"$r/root/.config/gh/hosts.yml"; echo "machine example" >"$r/root/.netrc"
    echo "build.example ssh-ed25519 AAAA" >"$r/.ssh/known_hosts"
    # the installer's kickstart, and the filesystem's own folder in /home, no account's home,
    # root's with mode 0700 as mkfs makes it
    echo "rootpw --iscrypted x" >"$r/root/anaconda-ks.cfg"
    mkdir -p "$r/home"; mkdir -m 0700 "$r/home/lost+found"
    : >"$r/dev/ttyS0"
    echo "2 5" >"$w/sessions"; echo 1 >"$w/procs"; touch "$w/nm-active" "$w/chronyd-active" "$w/timers-armed"
}
# run_fc WORLD CASE [root|user] ARGS...: finish-copy, as run_finish
run_fc() {
    local w=$S/w/$1 c=$2 who=$3 path=$P_USER; shift 3
    [ "$who" = root ] && path=$P_ROOT
    [ -z "${DROP_PATH:-}" ] || path=$DROP_PATH
    env -i HOME="$S" LANG=C.UTF-8 PATH="$path" MAKE_ROOT="$w/root" MAKE_WORLD="$w" MAKE_SCRATCH="$w/run" \
        bash "${FC_KIT:-$MAKE}/finish-copy" "$@" >"$S/out/$c.txt" 2>&1
    echo $?
}
FC_ARGS=(maker "$V" "$WA" "$WW")
COPY_MISSING="F3 H1 2.1 2.2 2.3 2.4 2.5 2.6 2.8 2.12 2.14 2.17 2.18 2.19 2.20 2.21 2.22 2.23 2.24 2.25"

copy c1; listing "$S/w/c1/root" >"$S/c1-before"
rc=$(run_fc c1 fc-plan root plan "${FC_ARGS[@]}")
listing "$S/w/c1/root" >"$S/c1-after"
if [ "$rc" = 0 ] && grep -qx "Every part stands but the copy's own: $COPY_MISSING." "$S/out/fc-plan.txt" && grep -q '^Ready\.' "$S/out/fc-plan.txt" \
    && cmp -s "$S/c1-before" "$S/c1-after" && ! grep -qE '^(systemd-run --unit=weaver-finish|userdel|useradd|systemctl stop) ' "$S/w/c1/calls"; then
    ok "finish-copy plan: on a copy it names the copy's missing parts, and changes nothing"
else bad "finish-copy plan: on a copy: exit $rc"; sed 's/^/      | /' "$S/out/fc-plan.txt"; fi
copy c2; rm "$S/w/c2/root/var/cache/libdnf5/repo.solv"
rc=$(run_fc c2 fc-plan-subset root plan "${FC_ARGS[@]}")
[ "$rc" = 0 ] && grep -qx "Every part stands but the copy's own: ${COPY_MISSING/ 2.14/}." "$S/out/fc-plan-subset.txt" \
    && ok "finish-copy plan: a copy whose package caches are already empty passes" || { bad "finish-copy plan: a subset of the copy's parts: exit $rc"; sed 's/^/      | /' "$S/out/fc-plan-subset.txt"; }

# fc_refuses WORLD CASE WHO RC REGEX DESC ARGS...: finish-copy refuses, and the job neither
# starts nor touches an account, nor powers anything off
fc_refuses() {
    local w=$1 c=$2 who=$3 want=$4 rx=$5 d=$6 rc; shift 6
    rc=$(run_fc "$w" "$c" "$who" "$@")
    if [ "$rc" = "$want" ] && grep -qE -- "$rx" "$S/out/$c.txt" && ! grep -qE '^(systemd-run --unit=weaver-finish |userdel|useradd|systemctl poweroff)' "$S/w/$w/calls"; then
        ok "finish-copy: $d"
    else bad "finish-copy: $d: exit $rc"; sed 's/^/      | /' "$S/out/$c.txt"; fi
}
copy c3
fc_refuses c3 fc-args root 2 '^Use: finish-copy plan\|start ACCOUNT' "four words are refused, exit 2" plan maker "$V" "$WA"
fc_refuses c3 fc-verb root 2 '^Use: finish-copy' "a verb it does not know is refused, exit 2" seal "${FC_ARGS[@]}"
fc_refuses c3 fc-name root 2 "^The account must be an account's name, not Maker!\.$" "an account's name it cannot be is refused, exit 2" plan 'Maker!' "$V" "$WA" "$WW"
fc_refuses c3 fc-version root 2 '^The version must be two numbers' "a version that is not two numbers is refused, exit 2" plan maker 6 "$WA" "$WW"
fc_refuses c3 fc-wa root 2 '^The WeaverAgent commit must be 40' "a short WeaverAgent commit is refused, exit 2" plan maker "$V" 1111 "$WW"
fc_refuses c3 fc-ww root 2 '^The WeaverWeb commit must be 40' "an upper-case WeaverWeb commit is refused, exit 2" plan maker "$V" "$WA" ABCDEFABCDEFABCDEFABCDEFABCDEFABCDEFABCD
fc_refuses c3 fc-user user 1 '^Not finished\. finish-copy runs only as root\.$' "not as root it refuses" plan "${FC_ARGS[@]}"
fc_refuses c3 fc-noaccount root 1 '^Not finished\. There is no account nomaker\.$' "an account that does not stand is refused" plan nomaker "$V" "$WA" "$WW"
fc_refuses c3 fc-root root 1 '^Not finished\. root is not the preparing account\.$' "root is not the preparing account" plan root "$V" "$WA" "$WW"
fc_refuses c3 fc-system root 1 '^Not finished\. weaver-pair is a system account, uid 983, not the preparing account\.$' "a system account is not the preparing account" plan weaver-pair "$V" "$WA" "$WW"
copy c4; echo "weaver:x:1001:1001::/home/weaver:/bin/bash" >>"$S/w/c4/root/etc/passwd"
fc_refuses c4 fc-starting root 1 '^Not finished\. weaver is not the preparing account\.$' "the starting account is not the preparing account" plan weaver "$V" "$WA" "$WW"
fc_refuses c4 fc-others root 1 '^Not finished\. Other accounts stand beside maker: weaver\.$' "a starting account that already stands is refused, as another account" plan "${FC_ARGS[@]}"
# A starting account the job's record names is the job's own, from an earlier run before its
# cut. One the record names with another uid is another account beside.
copy c4r; echo "weaver:x:1001:1001::/home/weaver:/bin/bash" >>"$S/w/c4r/root/etc/passwd"
mkdir -p "$S/w/c4r/root/var/lib/weaver-finish"; echo 1002 >"$S/w/c4r/root/var/lib/weaver-finish/starting-account"
fc_refuses c4r fc-record-other root 1 '^Not finished\. Other accounts stand beside maker: weaver\.$' "a starting account the job's record names with another uid is another account beside" plan "${FC_ARGS[@]}"
echo 1001 >"$S/w/c4r/root/var/lib/weaver-finish/starting-account"; mkdir -p "$S/w/c4r/root/home/weaver"; echo "weaver:x:1001:" >>"$S/w/c4r/root/etc/group"
rc=$(run_fc c4r fc-record-ours root plan "${FC_ARGS[@]}")
[ "$rc" = 0 ] && grep -q '^Ready\.' "$S/out/fc-record-ours.txt" && ok "finish-copy plan: a starting account the job's record names is the job's own, with its group and home" \
    || { bad "finish-copy plan: the job's own starting account: exit $rc"; sed 's/^/      | /' "$S/out/fc-record-ours.txt"; }
copy c4g; echo "weaver:x:1001:" >>"$S/w/c4g/root/etc/group"
fc_refuses c4g fc-group root 1 '^Not finished\. A group weaver stands, and no account of that name, so useradd would refuse to make it\.$' "a group named for the starting account, with no account, is refused" plan "${FC_ARGS[@]}"
copy c4h; mkdir -p "$S/w/c4h/root/home/weaver"
fc_refuses c4h fc-home root 1 '^Not finished\. /home/weaver stands, and no account of that name, so useradd would leave it to its old owner\.$' "a home named for the starting account, with no account, is refused" plan "${FC_ARGS[@]}"
# An account's SSH folder that is a link is refused before anything runs, naming where it
# leads: the cut would remove the link alone, and seal what it leads to.
copy c4l; rm -rf "$S/w/c4l/root/root/.ssh"; mkdir -p "$S/w/c4l/root/srv/keys"; echo private >"$S/w/c4l/root/srv/keys/id_ed25519"
ln -s /srv/keys "$S/w/c4l/root/root/.ssh"
fc_refuses c4l fc-ssh-link root 1 '^Not finished\. /root/\.ssh is a link to /srv/keys, so the cut would leave what it leads to in the image\.$' "root's SSH folder as a link is refused at plan, naming where it leads" plan "${FC_ARGS[@]}"
copy c4m; rm -rf "$S/w/c4m/root/.ssh"; mkdir -p "$S/w/c4m/root/srv/keys"; ln -s /srv/keys "$S/w/c4m/root/.ssh"
fc_refuses c4m fc-ssh-link-other root 1 '^Not finished\. /\.ssh is a link to /srv/keys, so the cut would leave what it leads to in the image\.$' "another account's SSH folder as a link is refused at start" start "${FC_ARGS[@]}"
# A folder in /home that no account names, hidden or not, a link among them, is refused:
# an account taken out without its home left it, and the cut reads no home but an
# account's, so a key, .netrc or token in it would be sealed. A home that leads out of the
# copy is refused too: the cut would remove an SSH folder on the machine running the job.
copy c4o; mkdir -p "$S/w/c4o/root/home/olduser/.config/gh"; echo token >"$S/w/c4o/root/home/olduser/.config/gh/hosts.yml"
fc_refuses c4o fc-orphan root 1 '^Not finished\. /home/olduser stands, and no account names it as its home, so what it holds would be sealed into the image\.$' "a home no account names is refused at plan" plan "${FC_ARGS[@]}"
copy c4d; mkdir -p "$S/w/c4d/root/home/.olduser/.ssh"; echo private >"$S/w/c4d/root/home/.olduser/.ssh/id_ed25519"
fc_refuses c4d fc-orphan-hidden root 1 '^Not finished\. /home/\.olduser stands, and no account names it as its home' "a hidden home no account names is refused at start" start "${FC_ARGS[@]}"
copy c4a; echo "svc:x:990:990::/home/svc:/sbin/nologin" >>"$S/w/c4a/root/etc/passwd"; ln -s /nonexistent-weaver-svc "$S/w/c4a/root/home/svc"
fc_refuses c4a fc-home-out root 1 '^Not finished\. /home/svc leads out of the copy, to /nonexistent-weaver-svc, so the cut would remove an SSH folder outside it\.$' "a home that leads out of the copy is refused at plan" plan "${FC_ARGS[@]}"
# The preparing account's folder stands only where /etc/passwd names it as that account's
# home: with maker's home /home/maker2, /home/maker is a home no account names.
copy c4p; sed -i 's#:/home/maker:#:/home/maker2:#' "$S/w/c4p/root/etc/passwd"; mkdir -p "$S/w/c4p/root/home/maker2"
fc_refuses c4p fc-orphan-own root 1 '^Not finished\. /home/maker stands, and no account names it as its home' "the preparing account's name is no exemption where its home is another" plan "${FC_ARGS[@]}"
# lost+found is the filesystem's own only as a real folder of root's with mode 0700. Any
# other entry in /home, a file among them, is refused.
copy c4f; chmod 0755 "$S/w/c4f/root/home/lost+found"
fc_refuses c4f fc-lost-open root 1 '^Not finished\. /home/lost\+found stands, and no account names it as its home' "a lost+found open to others is no exemption" plan "${FC_ARGS[@]}"
copy c4e; echo "$S/w/c4e/root/home/lost+found 1000" >>"$S/w/c4e/owners"
fc_refuses c4e fc-lost-owner root 1 '^Not finished\. /home/lost\+found stands, and no account names it as its home' "a lost+found not root's is no exemption" plan "${FC_ARGS[@]}"
copy c4t; echo "machine example" >"$S/w/c4t/root/home/.netrc"
fc_refuses c4t fc-home-file root 1 '^Not finished\. /home/\.netrc stands, and no account names it as its home' "a file in /home is refused" plan "${FC_ARGS[@]}"
# A /home that is a link is no copy of the target, and is refused before any home is read.
copy c4j; mkdir -p "$S/w/c4j/root/var"; mv "$S/w/c4j/root/home" "$S/w/c4j/root/var/home"; ln -s var/home "$S/w/c4j/root/home"
fc_refuses c4j fc-home-linked root 1 '^Not finished\. /home is a link to var/home, and the appliance holds it as a real folder, so this is no copy of it\.$' "a /home that is a link is refused" plan "${FC_ARGS[@]}"
# A name holding a line break is one name, never two lines that might each match a home.
copy c4w; mkdir "$S/w/c4w/root/home/$(printf 'maker\nx')"
fc_refuses c4w fc-home-break root 1 '^Not finished\. /home/maker$' "a name in /home holding a line break is one name, and refused" plan "${FC_ARGS[@]}"
copy c4k; mkdir -p "$S/w/c4k/root/root/.ssh"; echo key >"$S/w/c4k/root/root/.ssh/authorized_keys"
rc=$(run_fc c4k fc-plan-h3 root plan "${FC_ARGS[@]}")
[ "$rc" = 0 ] && grep -qx "Every part stands but the copy's own: F3 H1 H3 ${COPY_MISSING#F3 H1 }." "$S/out/fc-plan-h3.txt" \
    && ok "finish-copy plan: root's authorized_keys (H3) is the copy's own, since the cut takes every key" || { bad "finish-copy plan: H3: exit $rc"; sed 's/^/      | /' "$S/out/fc-plan-h3.txt"; }
copy c5; rm -f "$S/w/c5/running"
fc_refuses c5 fc-other-root root 1 'acts on the running copy, and MAKE_ROOT names another root' "under another root it refuses" plan "${FC_ARGS[@]}"
copy c6; rm "$S/w/c6/root/etc/systemd/coredump.conf.d/50-weaver-appliance.conf"; listing "$S/w/c6/root" >"$S/c6-before"
fc_refuses c6 fc-outside root 1 '^  I4 ' "plan: a part missing that the job does not do refuses, naming it" plan "${FC_ARGS[@]}"
grep -q '^Do each one on the build target, then make a new copy\.$' "$S/out/fc-outside.txt" && listing "$S/w/c6/root" | cmp -s - "$S/c6-before" \
    && ok "  and says to do it on the build target, and changes nothing" || bad "finish-copy plan: the refusal's advice, or the root changed"
fc_refuses c6 fc-start-outside root 1 '^  I4 ' "start: a part missing that the job does not do refuses, and no job starts" start "${FC_ARGS[@]}"
mkdir -p "$S/kit-fc-nocheck"; cp "$MAKE/finish-copy" "$S/kit-fc-nocheck/"; printf '#!/bin/bash\necho "2.1   ok"\necho "check-parts: line 9: stat: command not found"\nexit 2\n' >"$S/kit-fc-nocheck/check-parts"
copy c7; rc=$(FC_KIT=$S/kit-fc-nocheck run_fc c7 fc-nocheck root plan "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not finished\. check-parts did not run to its end: check-parts: line 9: stat: command not found$' "$S/out/fc-nocheck.txt" \
    && ok "finish-copy: a check-parts that does not run to its end refuses, with what it said" || bad "finish-copy: check-parts did not finish: exit $rc"
copy cu; listing "$S/w/cu/root" >"$S/cu-before"
rc=$(DROP_PATH=$(path_without root rpm) run_fc cu fc-unread root plan "${FC_ARGS[@]}")
listing "$S/w/cu/root" >"$S/cu-after"
[ "$rc" = 1 ] && grep -q '^Not finished\. check-parts could not read these parts:$' "$S/out/fc-unread.txt" \
    && grep -q '^  A1 *unread ' "$S/out/fc-unread.txt" && grep -q '^Install each program that a line names as not on this machine, then run finish-copy again\.$' "$S/out/fc-unread.txt" \
    && ! grep -q '^Ready\.' "$S/out/fc-unread.txt" && cmp -s "$S/cu-before" "$S/cu-after" \
    && ok "finish-copy plan: with no rpm it refuses, naming what check-parts could not read, and changes nothing" \
    || { bad "finish-copy plan: with no rpm: exit $rc"; sed 's/^/      | /' "$S/out/fc-unread.txt"; }
for is in missing unread; do
    copy cb; echo "$is" >"$S/w/cb/beside"; echo "$is" >"$S/w/fx/beside"
    rc=$(FC_KIT=$S/kit-beside run_fc cb "fc-beside-$is" root plan "${FC_ARGS[@]}"); says_beside "finish-copy plan" "fc-beside-$is" "$rc"
done
printf '#!/bin/bash\necho "A1    ok"\nexit 0\n' >"$S/kit-fc-nocheck/check-parts"
rc=$(FC_KIT=$S/kit-fc-nocheck run_fc c7 fc-nolist root plan "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not finished\. check-parts gave no line for list 2, read in the unit weaver-finish-read\. It said: A1    ok$' "$S/out/fc-nolist.txt" \
    && ok "finish-copy: a check-parts with no line for list 2 refuses" || bad "finish-copy: no list 2 lines: exit $rc"

copy s1
rc=$(run_fc s1 fc-start root start "${FC_ARGS[@]}")
r=$S/w/s1/root
UNIT_OPTS_LINE="--expand-environment=no -p SELinuxContext=system_u:system_r:unconfined_service_t:s0"
if [ "$rc" = 0 ] && [ "$(grep -c '^systemd-run --unit=weaver-finish ' "$S/w/s1/calls")" = 1 ] \
    && grep -qxF "systemd-run --unit=weaver-finish --collect --no-block $UNIT_OPTS_LINE --description=Finishing this copy as an appliance -- /usr/bin/bash /run/weaver-finish/make/finish-copy job maker $V $WA $WW" "$S/w/s1/calls" \
    && grep -q '^The job runs as the unit weaver-finish\. Log out now\.$' "$S/out/fc-start.txt"; then
    ok "finish-copy start: it starts the job once, as the transient unit weaver-finish, from /run/weaver-finish"
else bad "finish-copy start: exit $rc"; sed 's/^/      | /' "$S/out/fc-start.txt"; grep '^systemd-run' "$S/w/s1/calls" | sed 's/^/      | /'; fi
same=1; for f in check-parts seal finish finish-copy; do cmp -s "$MAKE/$f" "$r/run/weaver-finish/make/$f" || same=0; done
for f in "$ROOT"/walk/*; do cmp -s "$f" "$r/run/weaver-finish/walk/${f##*/}" || same=0; done
[ "$same" = 1 ] && [ "$(stat -c %a "$r/run/weaver-finish")" = 700 ] && ! grep -qE '^(userdel|systemctl stop) ' "$S/w/s1/calls" \
    && ok "  the kit's make/ and walk/ are copied there, 0700, and nothing else is done" || bad "finish-copy start: the copy in /run/weaver-finish, or an act"
# The reading before the start is made in a unit of its own with the job's options, waited
# for, and before the job's unit.
if grep -qxF "systemd-run --unit=weaver-finish-read --wait --pipe --quiet --collect $UNIT_OPTS_LINE --description=Reading the parts as the job will -E MAKE_ROOT=$S/w/s1/root -E MAKE_SCRATCH=$S/w/s1/run -- /usr/bin/bash $MAKE/check-parts" "$S/w/s1/calls" \
    && [ "$(grep -n '^systemd-run --unit=weaver-finish-read ' "$S/w/s1/calls" | cut -d: -f1)" -lt "$(grep -n '^systemd-run --unit=weaver-finish ' "$S/w/s1/calls" | cut -d: -f1)" ]; then
    ok "  the reading before it is made in the unit weaver-finish-read, with the job's own options, waited for"
else bad "finish-copy start: the reading's unit"; grep '^systemd-run' "$S/w/s1/calls" | sed 's/^/      | /'; fi
# Under SELinux's targeted policy a unit started from a root shell may not make sshd's
# throwaway key unless given the job's context. plan reads as the job does, so it reads
# Ready, and a refusal seen in a unit alone refuses at plan, with ssh-keygen's words.
copy u1; touch "$S/w/u1/unit-denies-keygen"
rc=$(run_fc u1 fc-unit-context root plan "${FC_ARGS[@]}")
[ "$rc" = 0 ] && grep -q '^Ready\.' "$S/out/fc-unit-context.txt" \
    && ok "finish-copy plan: a unit given the job's context makes sshd's throwaway key, and plan reads Ready" \
    || { bad "finish-copy plan: in a unit with the job's context: exit $rc"; sed 's/^/      | /' "$S/out/fc-unit-context.txt"; }
copy u2; touch "$S/w/u2/unit-denies-keygen-always"
rc=$(run_fc u2 fc-unit-denied root plan "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not finished\. check-parts reads these parts as missing, and the job does not do them:$' "$S/out/fc-unit-denied.txt" \
    && grep -qE '^  H2 +missing +a throwaway key for sshd, which ssh-keygen did not make: Saving key "/' "$S/out/fc-unit-denied.txt" \
    && ! grep -q '^systemd-run --unit=weaver-finish ' "$S/w/u2/calls" \
    && ok "finish-copy plan: a check the unit refuses refuses at plan, while the account is logged in, with ssh-keygen's words" \
    || { bad "finish-copy plan: a refusal in the unit alone: exit $rc"; sed 's/^/      | /' "$S/out/fc-unit-denied.txt"; }
copy u3; touch "$S/w/u3/systemd-run-read-fails"
fc_refuses u3 fc-read-fails root 1 '^Not finished\. check-parts gave no line for list 2, read in the unit weaver-finish-read\. It said: Failed to start transient service unit: Unit weaver-finish-read\.service' \
    "plan: a reading whose unit does not start refuses, with systemd-run's words" plan "${FC_ARGS[@]}"
copy s3; echo active >"$S/w/s3/finish-unit"; mkdir -p "$S/w/s3/root/run/weaver-finish/make"; echo running >"$S/w/s3/root/run/weaver-finish/make/finish-copy"
fc_refuses s3 fc-start-twice root 1 '^Not finished\. The unit weaver-finish reads active, not inactive, so a job may still run\.$' "start: a job that still runs refuses a second start" start "${FC_ARGS[@]}"
[ "$(cat "$S/w/s3/root/run/weaver-finish/make/finish-copy")" = running ] && ok "  before the running job's kit is touched" || bad "finish-copy start: a second start touched the running job's kit"
copy s2; touch "$S/w/s2/systemd-run-fails"
rc=$(run_fc s2 fc-start-fails root start "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not finished\. systemd-run did not start the job: Failed to start transient service unit' "$S/out/fc-start-fails.txt" \
    && ok "finish-copy start: a job systemd-run does not start refuses, with its words" || bad "finish-copy start: systemd-run failing: exit $rc"

# A rule visudo refuses in the cut refuses there: the copy holds no rule for weaver, and
# nothing powers off.
copy jv; touch "$S/w/jv/visudo-fails-late"
rc=$(run_fc jv fc-job-rule-late root job "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not finished\. The starting account.s sudo rule could not be laid as /etc/sudoers\.d/90-weaver: >>> /' "$S/out/fc-job-rule-late.txt" \
    && grep -q '^weaver-finish: The cut is made, so no account can log in over SSH' "$S/w/jv/root/dev/ttyS0" && ! grep -q '^systemctl poweroff$' "$S/w/jv/calls" \
    && [ ! -e "$S/w/jv/root/etc/sudoers.d/90-weaver" ] \
    && ok "finish-copy job: a rule visudo refuses in the cut refuses there, with its words, no rule laid, and nothing powers off" \
    || { bad "finish-copy job: a rule refused in the cut: exit $rc"; sed 's/^/      | /' "$S/out/fc-job-rule-late.txt"; }
copy jd; touch "$S/w/jd/disable-fails"
rc=$(run_fc jd fc-job-ssh-off root job "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not finished\. sshd\.service could not be disabled: Failed to disable unit: Access denied$' "$S/out/fc-job-ssh-off.txt" \
    && grep -q '^weaver-finish: The cut is made, so no account can log in over SSH' "$S/w/jd/root/dev/ttyS0" && ! grep -q '^systemctl poweroff$' "$S/w/jd/calls" \
    && ok "finish-copy job: SSH that cannot be turned off after the cut refuses, with systemctl's words, and nothing powers off" \
    || { bad "finish-copy job: a disable that fails: exit $rc"; sed 's/^/      | /' "$S/out/fc-job-ssh-off.txt"; }
# A kept home holding anything beyond /etc/skel's copies refuses at every verb, naming
# it, and the job removes nothing from it: here a service's home with a .netrc, and a
# history below the top of one, which the exemption for histories at its top does not
# cover. Each named home under /home is a real folder directly inside it, as is the
# preparing account's, whose home the cut removes whole: /home/.. would be the root.
fc_kept() {
    copy "$1"; local r=$S/w/$1/root
    mkdir -p "$r/etc/skel/.config"; echo "# rc" >"$r/etc/skel/.bashrc"
    echo "svc:x:985:985::/home/svc:/sbin/nologin" >>"$r/etc/passwd"
    mkdir -p "$r/home/svc"; cp "$r/etc/skel/.bashrc" "$r/home/svc/.bashrc"
}
fc_kept c5k; echo "machine example" >"$S/w/c5k/root/home/svc/.netrc"
fc_refuses c5k fc-kept-extra root 1 "^Not finished\. /home/svc/\.netrc stands, and it is no copy of /etc/skel's, so it would be sealed into the image with /home/svc\.$" "a kept home holding more than /etc/skel's copies is refused, naming it" plan "${FC_ARGS[@]}"
[ -f "$S/w/c5k/root/home/svc/.netrc" ] && ok "  and what it holds is left where it stands" || bad "finish-copy: a kept home's extra was removed"
fc_kept c5h; mkdir -p "$S/w/c5h/root/home/svc/.config"; echo ls >"$S/w/c5h/root/home/svc/.config/fish_history"
fc_refuses c5h fc-kept-history root 1 "^Not finished\. /home/svc/\.config/fish_history stands, and it is no copy" "a history below a kept home's top is no exemption" plan "${FC_ARGS[@]}"
fc_kept c5d; echo "ls" >"$S/w/c5d/root/home/svc/.bash_history"
rc=$(run_fc c5d fc-kept-top root plan "${FC_ARGS[@]}")
[ "$rc" = 0 ] && ok "finish-copy plan: a history at a kept home's top is 2.12's, and passes here" || { bad "finish-copy plan: a top history: exit $rc"; tail -n 3 "$S/out/fc-kept-top.txt" | sed 's/^/      | /'; }
# A /root that is a link is no copy of the target, and refuses before the cut, which would
# clear what it leads to.
copy c5r; mv "$S/w/c5r/root/root" "$S/w/c5r/root/root-real"; ln -s root-real "$S/w/c5r/root/root"
fc_refuses c5r fc-root-link root 1 '^Not finished\. /root is a link to root-real, and the appliance holds it as a real folder, so this is no copy of it\.$' "a /root that is a link is refused before the cut" plan "${FC_ARGS[@]}"
# A /etc/skel find cannot read whole refuses: an entry in it could stand unread.
copy c5u; mkdir -p "$S/w/c5u/root/etc/skel/held"; chmod 000 "$S/w/c5u/root/etc/skel/held"
fc_refuses c5u fc-skel-unread root 1 '^Not finished\. /etc/skel could not be read whole' "a /etc/skel find cannot read whole is refused" plan "${FC_ARGS[@]}"
chmod 755 "$S/w/c5u/root/etc/skel/held"
for spell in "/home/.." "/home/." "/home/../var"; do
    c=c5s$RANDOM; copy "$c"; echo "svc:x:985:985::$spell:/sbin/nologin" >>"$S/w/$c/root/etc/passwd"
    fc_refuses "$c" "fc-spelled-$c" root 1 "^Not finished\. ${spell//./\\.}, a home /etc/passwd names, is not a real folder directly inside /home" "a home spelled $spell is refused before anything reads or removes there" plan "${FC_ARGS[@]}"
done
copy c5l; mkdir -p "$S/w/c5l/root/srv/svc"; ln -s ../srv/svc "$S/w/c5l/root/home/svc"; echo "svc:x:985:985::/home/svc:/sbin/nologin" >>"$S/w/c5l/root/etc/passwd"
fc_refuses c5l fc-home-is-link root 1 "^Not finished\. /home/svc, a home /etc/passwd names, is not a real folder" "a named home that is a link is refused" plan "${FC_ARGS[@]}"
copy c5f; echo x >"$S/w/c5f/root/home/svc"; echo "svc:x:985:985::/home/svc:/sbin/nologin" >>"$S/w/c5f/root/etc/passwd"
fc_refuses c5f fc-home-is-file root 1 "^Not finished\. /home/svc, a home /etc/passwd names, is not a real folder" "a named home that is a file is refused" plan "${FC_ARGS[@]}"
# /etc/skel is read against its packages at plan, before the kept homes are read against
# it, so plan refuses a changed /etc/skel as the job would.
copy c5x; echo "S.5....T.  c /etc/skel/.bashrc" >"$S/w/c5x/rpm-verify"
fc_refuses c5x fc-skel-plan root 1 "^Not finished\. /etc/skel/\.bashrc is not its package's copy" "a changed /etc/skel is refused at plan" plan "${FC_ARGS[@]}"
copy c5m; sed -i 's#:/home/maker:#:/home/..:#' "$S/w/c5m/root/etc/passwd"
fc_refuses c5m fc-maker-dotdot root 1 "^Not finished\. maker's home is /home/\.\., not a real folder directly inside /home" "the preparing account's home spelled /home/.. is refused, so the cut never removes the root" plan "${FC_ARGS[@]}"
# A removal in the cut that fails refuses, naming what still stands, so seal is not left to
# find it after the cut: root's SSH folder, an entry in root's home, and a skeleton file
# rpm reads as changed, each in a /root the job cannot write.
for k in ssh root skel; do
    c=jr-$k; copy "$c"; r=$S/w/$c/root; rm -rf "$r/root/.ssh" "$r"/root/.*history "$r/root/.lesshst" "$r/root/.viminfo" "$r/root/anaconda-ks.cfg"
    case $k in
    ssh) mkdir -p "$r/root/.ssh"; echo host >"$r/root/.ssh/known_hosts"; want='^Not finished\. /root/\.ssh could not be removed: rm: cannot remove' ;;
    root) echo ks >"$r/root/anaconda-ks.cfg"; want='^Not finished\. /root/anaconda-ks\.cfg could not be removed: rm: cannot remove' ;;
    skel) find "$r/root" -mindepth 1 -maxdepth 1 -not -name '.bash*' -not -name .cshrc -not -name .tcshrc -exec rm -rf {} +
        echo "S.5....T.  c /root/.cshrc" >"$S/w/$c/rpm-verify"; want='^Not finished\. /root/\.cshrc could not be removed: rm: cannot remove' ;;
    esac
    chmod 0555 "$r/root"
    rc=$(run_fc "$c" "fc-job-rm-$k" root job "${FC_ARGS[@]}")
    chmod 0755 "$r/root"
    [ "$rc" = 1 ] && grep -qE -- "$want" "$S/out/fc-job-rm-$k.txt" \
        && ok "finish-copy job: a removal in the cut that fails ($k) refuses, naming what still stands" \
        || { bad "finish-copy job: a failed removal ($k): exit $rc"; tail -n 4 "$S/out/fc-job-rm-$k.txt" | sed 's/^/      | /'; }
done
copy j1; echo "S.5....T.  c /root/.cshrc" >"$S/w/j1/rpm-verify"
rc=$(run_fc j1 fc-job root job "${FC_ARGS[@]}")
r=$S/w/j1/root
if [ "$rc" = 0 ] && [ "$(grep -c '^systemctl poweroff$' "$S/w/j1/calls")" = 1 ] && grep -q '^weaver-finish: .*Powering off\.$' "$r/dev/ttyS0"; then
    ok "finish-copy job: a whole copy is finished, and powered off with one call, its lines on the serial console"
else bad "finish-copy job: a whole copy: exit $rc"; sed 's/^/      | /' "$S/out/fc-job.txt"; fi
at() { grep -n -- "$1" "$S/w/j1/calls" | head -n 1 | cut -d: -f1; }
t=$(at '^loginctl terminate-user maker$'); a=$(at '^useradd '); d=$(at '^dnf clean all$'); m=$(at '^systemctl stop \*\.timer$')
u=$(at '^userdel maker$'); n=$(at '^systemctl stop NetworkManager.service$')
[ -n "$t" ] && [ -n "$a" ] && [ -n "$d" ] && [ -n "$m" ] && [ -n "$u" ] && [ -n "$n" ] \
    && [ "$t" -lt "$a" ] && [ "$a" -lt "$d" ] && [ "$d" -lt "$m" ] && [ "$m" -lt "$u" ] && [ "$u" -lt "$n" ] \
    && [ "$(grep -c '^loginctl show-user maker --property=Sessions --value$' "$S/w/j1/calls")" = 6 ] \
    && [ "$(grep -c '^timeout --kill-after=10 120 ' "$S/w/j1/calls")" -ge 3 ] && ! grep -q '^userdel -r maker$' "$S/w/j1/calls" \
    && [ -z "$(awk '/^(dnf clean all|systemctl stop (\*\.timer|NetworkManager\.service|chronyd\.service))$/ && prev != "timeout --kill-after=10 120 " $0 { print } { prev = $0 }' "$S/w/j1/calls")" ] \
    && ok "  in order: both sessions waited out, maker's manager ended, step 18, the caches, every timer stopped, then the cut: userdel without -r, then NetworkManager stopped, each wait bounded at 120 seconds" \
    || { bad "finish-copy job: the order of its calls"; grep -E '^(loginctl|useradd|dnf|systemctl stop|userdel)' "$S/w/j1/calls" | sed 's/^/      | /'; }
grep -q '^Before the cut: ' "$S/out/fc-job.txt" && grep -q '^The cut: ' "$S/out/fc-job.txt" \
    && [ "$(grep -n '^Before the cut, every part stands but the cut' "$S/out/fc-job.txt" | cut -d: -f1)" -lt "$(grep -n '^The cut: ' "$S/out/fc-job.txt" | cut -d: -f1)" ] \
    && ok "  it says where the cut is, after its second reading of check-parts" || bad "finish-copy job: the cut's lines, or the reading before it"
di=$(grep -nxF -- "systemctl --root=$r disable -- sshd.service" "$S/w/j1/calls" | head -n 1 | cut -d: -f1)
[ -n "$di" ] && [ -n "$u" ] && [ "$di" -gt "$u" ] && [ "$(sed -n "$((di - 1))p" "$S/w/j1/calls")" = "timeout --kill-after=10 120 systemctl --root=$r disable -- sshd.service" ] \
    && grep -qx 'sshd.service disabled' "$S/w/j1/units" && ! grep -qF -- 'disable -- sshd.socket' "$S/w/j1/calls" \
    && grep -q '^SSH off: sshd.service and sshd.socket are disabled' "$S/out/fc-job.txt" \
    && ok "  SSH is turned off after the cut, bounded, and a unit already off is left alone" \
    || { bad "finish-copy job: SSH off after the cut"; grep -E '^(userdel|systemctl --root|timeout --kill-after=10 120 systemctl --root)' "$S/w/j1/calls" | sed 's/^/      | /'; }
[ -f "$r/etc/NetworkManager/conf.d/50-weaver-appliance.conf" ] && [ -f "$r/etc/systemd/system-preset/10-weaver-appliance.preset" ] \
    && ok "  NetworkManager's drop-in and the appliance's preset stand after the cut" || bad "finish-copy job: the cut took NetworkManager's drop-in or the preset"
[ -f "$r/etc/machine-id" ] && [ ! -L "$r/etc/machine-id" ] && [ ! -s "$r/etc/machine-id" ] && [ "$(/usr/bin/stat -c %a -- "$r/etc/machine-id")" = 444 ] \
    && ok "  the machine identity is an empty file, mode 0444, after the cut, so the copy's first start is no first boot" \
    || { bad "finish-copy job: the machine identity after the cut"; ls -l "$r/etc/machine-id" 2>&1 | sed 's/^/      | /'; }
rm -f "$S/w/j1/running"
rc=$(run_cp j1 fc-after root)
off=$(awk '$2 != "ok" && $2 != "waits" { print $1 "=" $2 }' "$S/out/fc-after.txt" | grep -E '^([A-I][0-9]*|2\.[0-9]+)=' | tr '\n' ' ')
[ "$rc" = 0 ] && [ -z "$off" ] && ok "  after the power-off, check-parts under the root reads every part ok but the operator's" \
    || { bad "finish-copy job: after the power-off: exit $rc, lines off: $off"; grep -E ' missing ' "$S/out/fc-after.txt" | sed 's/^/      | /'; }
[ "$(cat "$r/etc/hosts")" = "$(printf '%s\n' '127.0.0.1 localhost.localdomain localhost' '::1 localhost6.localdomain6 localhost6')" ] \
    && ok "  /etc/hosts keeps the loopback's lines alone, with cloud-init's header and the build target's names gone" || { bad "finish-copy job: /etc/hosts"; sed 's/^/      | /' "$r/etc/hosts"; }
[ -z "$(ls -A "$r/etc/NetworkManager/system-connections")" ] && [ ! -e "$r/etc/NetworkManager/conf.d/99-cloud-init.conf" ] \
    && [ "$(ls -A "$r/etc/sudoers.d")" = 90-weaver ] && [ ! -e "$r/home/maker" ] && [ -d "$r/home/weaver" ] \
    && [ ! -e "$r/root/.ssh/authorized_keys2" ] && [ ! -e "$r/var/spool/mail/maker" ] && ! grep -qE '(:|,)maker(,|$)' "$r/etc/group" \
    && ok "  every connection file, cloud-init's drop-in, the sudo rule, maker's home, mail spool and groups, and root's other key file are gone, and weaver's home stands" || bad "finish-copy job: a file the job takes out stands"
v1=$(at "^visudo -cf $r/var/lib/weaver-finish/sudo-rule\$"); v2=$(at "^visudo -cf $r/etc/sudoers\.d/90-weaver\.new\$")
[ "$(cat "$r/etc/sudoers.d/90-weaver")" = 'weaver ALL=(ALL) NOPASSWD: ALL' ] && [ "$(/usr/bin/stat -c %a -- "$r/etc/sudoers.d/90-weaver")" = 440 ] \
    && [ -n "$v1" ] && [ -n "$v2" ] && [ -n "$u" ] && [ "$v1" -lt "$u" ] && [ "$u" -lt "$v2" ] && [ ! -e "$r/etc/sudoers.d/90-weaver.new" ] \
    && ok "  weaver's sudo rule, read by visudo before the cut and again under a name sudo does not read, stands alone in /etc/sudoers.d, 0440: its sudo asks no password" \
    || { bad "finish-copy job: weaver's sudo rule"; ls -l "$r/etc/sudoers.d" 2>&1 | sed 's/^/      | /'; grep '^visudo' "$S/w/j1/calls" | sed 's/^/      | /'; }
[ ! -e "$r/root/.ssh" ] && [ ! -e "$r/.ssh" ] && [ ! -e "$r/root/.config" ] && [ ! -e "$r/root/.netrc" ] \
    && [ "$(ls -A "$r/root" | LC_ALL=C sort | tr '\n' ' ')" = ".bash_logout .bash_profile .bashrc .tcshrc " ] \
    && ok "  every account's SSH folder and root's credentials are gone, and root's home keeps its skeleton alone, a skeleton file rpm reads changed gone too" || bad "finish-copy job: root's home holds: $(ls -A "$r/root" | tr '\n' ' '), / holds .ssh: $([ -e "$r/.ssh" ] && echo yes || echo no)"
gone=1; for f in passwd shadow group gshadow subuid subgid; do [ ! -e "$r/etc/$f-" ] || gone=0; done
[ "$gone" = 1 ] && [ ! -e "$r/var/lib/weaver-finish" ] && [ "$(awk -F: '$1 == "weaver" { print $3 }' "$r/etc/passwd")" = 1001 ] \
    && ok "  the account files' backups and the job's record are gone, and weaver took the next uid, 1001" || bad "finish-copy job: a backup, the record, or weaver's uid"

# job_refuses WORLD CASE REGEX DESC: the job refuses, says the copy stays running, on the
# serial console too, and powers nothing off
job_refuses() {
    local w=$1 c=$2 rx=$3 d=$4 rc
    rc=$(run_fc "$w" "$c" root job "${FC_ARGS[@]}")
    if [ "$rc" = 1 ] && grep -qE -- "$rx" "$S/out/$c.txt" && grep -q '^The copy stays running\.$' "$S/out/$c.txt" \
        && grep -q '^weaver-finish: The copy stays running\.$' "$S/w/$w/root/dev/ttyS0" && ! grep -q '^systemctl poweroff$' "$S/w/$w/calls"; then
        ok "finish-copy job: $d"
    else bad "finish-copy job: $d: exit $rc"; sed 's/^/      | /' "$S/out/$c.txt"; fi
}
copy j2; echo 999 >"$S/w/j2/sessions"
job_refuses j2 fc-job-session '^Not finished\. maker still has a session after 120 seconds\.$' "a session that stands past the bound refuses"
! grep -qE '^(userdel|useradd|systemctl stop)' "$S/w/j2/calls" && [ "$(grep -c '^loginctl show-user' "$S/w/j2/calls")" = 61 ] \
    && ok "  after 61 reads of maker's sessions, before any account or service is touched" || bad "finish-copy job: the session's bound, or an act before it"
copy j3; echo 999 >"$S/w/j3/procs"
job_refuses j3 fc-job-procs '^Not finished\. Processes of maker still run 30 seconds after its last session ended\.$' "processes that stand past the bound refuse"
! grep -q '^userdel' "$S/w/j3/calls" && ok "  before userdel" || bad "finish-copy job: userdel ran with maker's processes standing"
copy j4; touch "$S/w/j4/userdel-fails"
job_refuses j4 fc-job-userdel '^Not finished\. userdel did not take out maker: userdel: user maker is currently used by process 4242$' "userdel failing refuses, with its words"
# The cut. A refusal at each step before it leaves the preparing account, its key, its sudo
# rule and the host keys standing, and a second start then finishes. Fields: the world's
# name, how the step is made to refuse, how it is put right, and the refusal's words.
# Words a program said that name a path in the scratch folder are read up to that path,
# since the job keeps 200 characters of them (said), and a deeper folder, as in a
# perturbation driver's copy, puts their end past the cut.
way_in() {
    local r=$S/w/$1/root
    grep -q '^maker:' "$r/etc/passwd" && [ -f "$r$(awk -F: '$1 == "maker" { print $6 }' "$r/etc/passwd")/.ssh/authorized_keys" ] && [ -f "$r/etc/sudoers.d/90-cloud-init-users" ] \
        && [ -f "$r/etc/ssh/ssh_host_ed25519_key" ] && [ -f "$r/etc/NetworkManager/system-connections/cloud-init-eth0.nmconnection" ] \
        && [ -f "$r/etc/NetworkManager/system-connections/eth1.nmconnection" ]
}
while IFS='|' read -r f brk fix rx; do
    copy "j-$f"; w=$S/w/j-$f
    (cd "$w" && eval "$brk")
    job_refuses "j-$f" "fc-job-$f" "$rx" "$f refusing refuses before the cut"
    if way_in "j-$f" && grep -q '^The cut is not made: the preparing account, its key, its sudo rule, the host keys and the connection files stand as they stood\.' "$S/out/fc-job-$f.txt"; then
        ok "  and leaves maker, its key, its sudo rule, the host keys and both connection files standing, and says so"
    else bad "finish-copy job: $f refusing took the way in"; fi
    (cd "$w" && eval "$fix")
    rc=$(run_fc "j-$f" "fc-again-$f" root start "${FC_ARGS[@]}")
    rc2=$(run_fc "j-$f" "fc-again-job-$f" root job "${FC_ARGS[@]}")
    rm -f "$w/running"; rc3=$(run_cp "j-$f" "fc-again-after-$f" root)
    off=$(awk '$2 != "ok" && $2 != "waits" { print $1 "=" $2 }' "$S/out/fc-again-after-$f.txt" | grep -E '^([A-I][0-9]*|2\.[0-9]+)=' | tr '\n' ' ')
    if [ "$rc" = 0 ] && [ "$rc2" = 0 ] && [ "$rc3" = 0 ] && [ -z "$off" ] && [ "$(grep -c '^systemctl poweroff$' "$w/calls")" = 1 ] \
        && [ "$(grep -c '^useradd ' "$w/calls")" -le 2 ] && [ "$(awk -F: '$1 == "weaver"' "$w/root/etc/passwd" | wc -l)" = 1 ]; then
        ok "  then a second start goes through and finishes the copy, every part ok after"
    else bad "finish-copy job: a second start after $f refusing: start $rc, job $rc2, after $rc3, lines off: $off"; sed 's/^/      | /' "$S/out/fc-again-job-$f.txt" | tail -n 8; fi
done <<'ROWS'
session|echo "999 999" >sessions|echo "0 0" >sessions|^Not finished\. maker still has a session after 120 seconds\.$
rpm-verify|touch rpm-verify-fails|rm rpm-verify-fails|^Not finished\. rpm could not read rootfiles' record: error: cannot open Packages database
kept-extra|echo "echo machine >root/home/weaver/.netrc" >at-useradd|rm at-useradd root/home/weaver/.netrc|^Not finished\. /home/weaver/\.netrc stands, and it is no copy of /etc/skel's
skel-changed|echo "S.5....T.  c /etc/skel/.bashrc" >rpm-verify|rm rpm-verify|^Not finished\. /etc/skel/\.bashrc is not its package's copy \(rpm reads S\.5\.\.\.\.T\.\)
skel-unowned|mkdir -p root/etc/skel && echo x >root/etc/skel/.netrc && echo /etc/skel/.netrc >rpm-unowned|rm rpm-unowned root/etc/skel/.netrc|^Not finished\. /etc/skel/\.netrc stands, and no package owns it
skel-verify|touch rpm-verifyf-fails|rm rpm-verifyf-fails|^Not finished\. rpm could not read /etc/skel/\.bashrc against its package: error: cannot open Packages database
skel-late|echo "echo \"S.5....T.  c /etc/skel/.bashrc\" >rpm-verify" >at-terminate|rm at-terminate rpm-verify|^Not finished\. /etc/skel/\.bashrc is not its package's copy
orphan-late|echo "mkdir root/home/olduser" >at-terminate|rm at-terminate && rmdir root/home/olduser|^Not finished\. /home/olduser stands, and no account names it as its home
ssh-link-late|echo "rm -rf root/root/.ssh && mkdir -p root/srv/keys && ln -s /srv/keys root/root/.ssh" >at-terminate|rm at-terminate root/root/.ssh|^Not finished\. /root/\.ssh is a link to /srv/keys, so the cut would leave what it leads to in the image\.$
procs|echo 999 >procs|echo 0 >procs|^Not finished\. Processes of maker still run 30 seconds after its last session ended\.$
useradd|touch useradd-fails|rm useradd-fails|^Not finished\. useradd did not make weaver: useradd: cannot lock
useradd-partway|touch useradd-partway|rm useradd-partway|^Not finished\. useradd did not make weaver: useradd: cannot set SELinux context
record|chmod 0555 root/var/lib|chmod 0755 root/var/lib|^Not finished\. The job's record of weaver could not be written in /var/lib/weaver-finish: mkdir: cannot create directory 
chpasswd|touch chpasswd-fails|rm chpasswd-fails|^Not finished\. chpasswd did not set weaver's first password: chpasswd: cannot open
chage|touch chage-fails|rm chage-fails|^Not finished\. chage did not expire weaver's first password: chage: cannot lock
usermod|touch usermod-fails|rm usermod-fails|^Not finished\. usermod did not lock root's password: usermod: cannot lock
visudo|touch visudo-fails|rm visudo-fails|^Not finished\. visudo does not take the starting account's sudo rule: >>> /
sudoers|sed -i '/^#includedir/d' root/etc/sudoers|echo '#includedir /etc/sudoers.d' >>root/etc/sudoers|^Not finished\. /etc/sudoers does not end in the include of /etc/sudoers\.d, so sudo would not read the starting account's rule\.$
sudoers-uid|echo '#1000 ALL=(ALL) PASSWD: ALL' >>root/etc/sudoers|sed -i '/^#1000 /d' root/etc/sudoers|^Not finished\. /etc/sudoers does not end in the include of /etc/sudoers\.d, so sudo would not read the starting account's rule\.$
dnf|touch dnf-fails|rm dnf-fails|^Not finished\. dnf did not empty the package caches: Failed to clean cache
dnf-hang|echo "dnf clean all" >hangs|rm hangs|^Not finished\. dnf clean all did not end within 120 seconds\.$
dnf-killed|echo "dnf clean all" >killed|rm killed|^Not finished\. dnf clean all did not end within 120 seconds\.$
hosts-read|chmod 0000 root/etc/hosts|chmod 0644 root/etc/hosts|^Not finished\. /etc/hosts could not be read: cat: /
hosts|chmod 0444 root/etc/hosts|chmod 0644 root/etc/hosts|^Not finished\. /etc/hosts could not be written: .+$
timers|touch timers-stop-fails|rm timers-stop-fails|^Not finished\. The timers did not stop, so one could write its stamp again after the cut: Failed to stop logrotate\.timer: Transaction is destructive\.$
timers-hang|echo "systemctl stop *.timer" >hangs|rm hangs|^Not finished\. systemctl stop \*\.timer did not end within 120 seconds\.$
home|sed -i 's#:/home/maker:#:/srv/maker:#' root/etc/passwd && mkdir -p root/srv && mv root/home/maker root/srv/maker|mv root/srv/maker root/home/maker && sed -i 's#:/srv/maker:#:/home/maker:#' root/etc/passwd|^Not finished\. maker's home is /srv/maker, not a real folder directly inside /home, so the cut could not remove it as that home alone\.$
reading|mkdir root/root/held && touch root/root/held/.bash_history && chmod 0555 root/root/held|chmod 0755 root/root/held|^  2\.12 
userdel|touch userdel-fails|rm userdel-fails|^Not finished\. userdel did not take out maker: userdel: user maker is currently used by process 4242$
ROWS
# The hosts refusal's reason is bash's own: its error for the write, which names the job's
# script and its line, then the file. The job cuts a reason at 200 characters (said), so
# where the checkout's folder makes both paths long, as in a perturbation's copy, the end
# is cut off. The reason is either whole, ending in the file and Permission denied, or
# exactly 200 characters and beginning at the job's script and its line.
reason=$(sed -n 's/^Not finished\. \/etc\/hosts could not be written: //p' "$S/out/fc-job-hosts.txt")
if [[ $reason == */finish-copy:\ line\ [0-9]*:\ */etc/hosts:\ Permission\ denied ]] \
    || { [ "${#reason}" = 200 ] && [[ $reason == */finish-copy:\ line\ [0-9]*:\ * ]]; }; then
    ok "  the hosts refusal carries bash's own reason, whole, or cut at 200 characters where the folder's paths are long"
else bad "finish-copy job: the hosts refusal's reason (${#reason} characters): $reason"; fi
grep -q '^Not finished\. Before the cut, check-parts reads these parts as missing, and neither the cut nor seal does them:$' "$S/out/fc-job-reading.txt" \
    && ! sed -n '1,/^systemd-run /p' "$S/w/j-reading/calls" | grep -q '^userdel' \
    && ok "  the reading before the cut names what neither the cut nor seal does" || bad "finish-copy job: the reading before the cut's words"
[ "$(grep -c '^userdel -r weaver$' "$S/w/j-record/calls")" = 1 ] && grep -q '^weaver was taken out again\. See that /var/lib/weaver-finish can be written, then run start again\.$' "$S/out/fc-job-record.txt" \
    && ok "  a record that cannot be written takes the starting account out again, and says so" || bad "finish-copy job: the record's refusal left weaver standing"
[ "$(grep -c '^userdel -r weaver$' "$S/w/j-useradd-partway/calls")" = 1 ] && grep -q '^weaver was taken out again\. See to it, then run start again\.$' "$S/out/fc-job-useradd-partway.txt" \
    && ok "  a useradd that fails after writing the account has the account taken out again, and says so" || bad "finish-copy job: useradd failing partway left weaver standing, or did not say so"
grep -q '^weaver does not stand\. See to it, then run start again\.$' "$S/out/fc-job-useradd.txt" \
    && ok "  a useradd that fails before writing the account says weaver does not stand" || bad "finish-copy job: useradd failing did not say weaver's state"
# The clean-up of a starting account that fails says the copy holds it half made.
copy j-halfmade; w=$S/w/j-halfmade; chmod 0555 "$w/root/var/lib"; touch "$w/userdel-fails"
job_refuses j-halfmade fc-job-halfmade "^Not finished\. The job's record of weaver could not be written in /var/lib/weaver-finish: mkdir: cannot create directory " "a record that cannot be written, and a clean-up that fails, refuse"
chmod 0755 "$w/root/var/lib"
grep -q '^weaver stands half made, and userdel could not take it out: userdel: user weaver is currently used by process 4242\. Take it out with userdel -r weaver, then run start again\.$' "$S/out/fc-job-halfmade.txt" \
    && grep -q '^weaver:' "$w/root/etc/passwd" && way_in j-halfmade \
    && ok "  saying weaver stands half made and how to take it out, the way in standing" || { bad "finish-copy job: a failed clean-up's words"; sed 's/^/      | /' "$S/out/fc-job-halfmade.txt"; }
# A userdel that writes the account files and fails after them: the cut is made all the same.
copy j-partway; w=$S/w/j-partway; touch "$w/userdel-partway"
rc=$(run_fc j-partway fc-job-partway root job "${FC_ARGS[@]}")
rm -f "$w/running"; rc3=$(run_cp j-partway fc-after-partway root)
off=$(awk '$2 != "ok" && $2 != "waits" { print $1 "=" $2 }' "$S/out/fc-after-partway.txt" | grep -E '^([A-I][0-9]*|2\.[0-9]+)=' | tr '\n' ' ')
if [ "$rc" = 0 ] && [ "$rc3" = 0 ] && [ -z "$off" ] && [ "$(grep -c '^systemctl poweroff$' "$w/calls")" = 1 ] \
    && grep -q "^userdel ended with an error (userdel: cannot remove entry 'maker' from /etc/subuid), and maker no longer stands, so the cut is made and the job goes on\.$" "$S/out/fc-job-partway.txt" \
    && [ ! -e "$w/root/home/maker" ] && [ ! -e "$w/root/var/spool/mail/maker" ]; then
    ok "finish-copy job: a userdel that fails after writing the account files makes the cut all the same, says so, and the job finishes, the home and mail spool removed"
else bad "finish-copy job: userdel failing partway: exit $rc, after $rc3, lines off: $off"; sed 's/^/      | /' "$S/out/fc-job-partway.txt" | tail -n 8; fi
[ "$(grep -c '^useradd ' "$S/w/j-chpasswd/calls")" = 1 ] && grep -q '^weaver stands, made by an earlier run of this job before its cut\.$' "$S/out/fc-again-job-chpasswd.txt" \
    && ok "  a second start keeps the starting account the first made, by the job's record" || bad "finish-copy job: a second start made the starting account again"
# After the cut a refusal says the way in is gone.
for f in nm-stop chronyd-stop nm-hang; do
    copy "j-$f"
    case $f in
    nm-stop) touch "$S/w/j-$f/$f-fails"; rx='^Not finished\. NetworkManager did not stop, so its state would be written again: Job for NetworkManager\.service canceled\.$' ;;
    chronyd-stop) touch "$S/w/j-$f/$f-fails"; rx='^Not finished\. chronyd did not stop, so its drift would be written again: Job for chronyd\.service canceled\.$' ;;
    nm-hang) echo "systemctl stop NetworkManager.service" >"$S/w/j-$f/hangs"; rx='^Not finished\. systemctl stop NetworkManager\.service did not end within 120 seconds\.$' ;;
    esac
    job_refuses "j-$f" "fc-job-$f" "$rx" "$f failing refuses"
    grep -q '^The cut is made, so no account can log in over SSH\. These lines are the record\.$' "$S/out/fc-job-$f.txt" \
        && ok "  after the cut, and says the way in is gone" || bad "finish-copy job: $f's refusal does not say the cut is made"
done
# A stand-in kit sits in $S, so its walk/ is $S/walk, a copy of this repository's.
mkdir -p "$S/kit-fc-seal" "$S/walk"; cp "$MAKE"/{check-parts,finish,finish-copy} "$S/kit-fc-seal/"; cp -rp "$MAKE/program-check" "$S/kit-fc-seal/"; cp -p "$ROOT"/walk/* "$S/walk/"
printf '#!/bin/bash\necho "Not sealed. A stand-in seal."\nexit 1\n' >"$S/kit-fc-seal/seal"
copy j5
rc=$(FC_KIT=$S/kit-fc-seal run_fc j5 fc-job-seal root job "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not sealed\. A stand-in seal\.$' "$S/out/fc-job-seal.txt" && grep -q '^Not finished\. seal did not seal this copy\.$' "$S/out/fc-job-seal.txt" \
    && ! grep -q '^systemctl poweroff$' "$S/w/j5/calls" && ok "finish-copy job: seal refusing refuses, with seal's words, and nothing powers off" || { bad "finish-copy job: seal refusing: exit $rc"; sed 's/^/      | /' "$S/out/fc-job-seal.txt"; }
mkdir -p "$S/kit-fc-finish"; cp "$MAKE"/{check-parts,seal,finish-copy} "$S/kit-fc-finish/"; cp -rp "$MAKE/program-check" "$S/kit-fc-finish/"
printf '#!/bin/bash\necho "Not powered off. A stand-in finish."\nexit 1\n' >"$S/kit-fc-finish/finish"
copy j6
rc=$(FC_KIT=$S/kit-fc-finish run_fc j6 fc-job-finish root job "${FC_ARGS[@]}")
[ "$rc" = 1 ] && grep -q '^Not powered off\. A stand-in finish\.$' "$S/out/fc-job-finish.txt" && grep -q '^Not finished\. finish did not finish this copy\.$' "$S/out/fc-job-finish.txt" \
    && grep -q '^The copy stays running\.$' "$S/out/fc-job-finish.txt" && ok "finish-copy job: finish refusing refuses, with finish's words" || { bad "finish-copy job: finish refusing: exit $rc"; sed 's/^/      | /' "$S/out/fc-job-finish.txt"; }
copy j7; rm "$S/w/j7/root/etc/systemd/coredump.conf.d/50-weaver-appliance.conf"
job_refuses j7 fc-job-outside '^  I4 ' "a part missing that the job does not do refuses, naming it"
! grep -qE '^(loginctl|userdel|useradd|systemctl stop)' "$S/w/j7/calls" && ok "  before it waits on maker's sessions or touches an account or a service" \
    || bad "finish-copy job: an act before plan's reading"

# /etc/hosts as it stands on the build target (the reading of 2026-11-26), with
# its name written here as builder: cloud-init's template, whose comments and blank lines
# go with its header, and the build target's two lines.
copy j8
printf '%s\n' "# Your system has configured 'manage_etc_hosts' as True." '# As a result, if you wish for changes to this file to persist' \
    '# then you will need to either' '# a.) make changes to the master file in /etc/cloud/templates/hosts.redhat.tmpl' \
    "# b.) change or remove the value of 'manage_etc_hosts' in" '#     /etc/cloud/cloud.cfg or cloud-config from user-data' '# ' \
    '# The following lines are desirable for IPv4 capable hosts' '127.0.0.1 builder builder' '127.0.0.1 localhost.localdomain localhost' \
    '127.0.0.1 localhost4.localdomain4 localhost4' '' '# The following lines are desirable for IPv6 capable hosts' '::1 builder builder' \
    '::1 localhost.localdomain localhost' '::1 localhost6.localdomain6 localhost6' >"$S/w/j8/root/etc/hosts"
rc=$(run_fc j8 fc-job-hosts root job "${FC_ARGS[@]}")
[ "$rc" = 0 ] && [ "$(cat "$S/w/j8/root/etc/hosts")" = "$(printf '%s\n' '127.0.0.1 localhost.localdomain localhost' '127.0.0.1 localhost4.localdomain4 localhost4' \
    '::1 localhost.localdomain localhost' '::1 localhost6.localdomain6 localhost6')" ] \
    && ok "finish-copy job: the build target's /etc/hosts keeps its four loopback lines alone" || { bad "finish-copy job: the build target's /etc/hosts: exit $rc"; sed 's/^/      | /' "$S/w/j8/root/etc/hosts"; }

# Keys under /home and /var, each its own filesystem as on the build target: in a mount
# namespace of the test's own (unshare --map-root-user, no privilege), each is a tmpfs
# holding what it held, which find -xdev from / does not enter. ns-mounts ROOT OUT CMD...
# runs CMD there and lists every key file left under the two in OUT.
cat >"$S/ns-mounts" <<'EOF'
#!/bin/bash
r=$1 out=$2; shift 2
for d in var home; do
    cp -a "$r/$d" "$r/.$d-image" && mount -t tmpfs weaver-test "$r/$d" && cp -a "$r/.$d-image/." "$r/$d/" && rm -rf "$r/.$d-image" || exit 9
done
"$@"; rc=$?
find "$r/var" "$r/home" -name 'authorized_keys*' >"$out" 2>&1
exit $rc
EOF
chmod 0755 "$S/ns-mounts"
ns_run() { # ns_run WORLD CASE PROGRAM ARGS...: as run_fc, as root, inside ns-mounts
    local w=$S/w/$1 c=$2 prog=$3; shift 3
    unshare --map-root-user --mount "$S/ns-mounts" "$w/root" "$S/out/$c.keys" env -i HOME="$S" LANG=C.UTF-8 PATH="$P_ROOT" \
        MAKE_ROOT="$w/root" MAKE_WORLD="$w" MAKE_SCRATCH="$w/run" bash "$MAKE/$prog" "$@" >"$S/out/$c.txt" 2>&1
    echo $?
}
if unshare --map-root-user --mount true 2>/dev/null; then
    # One key a case, on one filesystem, and the line names it, so each scan is read alone.
    for fs in var home; do
        complete "m1$fs"; k=/$fs/stray/.ssh/authorized_keys; [ "$fs" = var ] && k=/var/lib/stray/.ssh/authorized_keys
        mkdir -p "$S/w/m1$fs/root${k%/*}"; echo key >"$S/w/m1$fs/root$k"
        rc=$(ns_run "m1$fs" "ns-parts-$fs" check-parts)
        [ "$rc" = 1 ] && [ "$(status_of "ns-parts-$fs" 2.4)" = missing ] && grep -qF "every authorized key, $k among them" "$S/out/ns-parts-$fs.txt" \
            && ok "check-parts 2.4: a key under /$fs alone, its own filesystem, is missing, by its path" \
            || { bad "check-parts 2.4: a key under /$fs on its own filesystem: exit $rc"; grep -E '^2\.4 ' "$S/out/ns-parts-$fs.txt" | sed 's/^/      | /'; }
    done
    copy m2; echo "stray:x:991:991::/home/stray:/sbin/nologin" >>"$S/w/m2/root/etc/passwd"
    mkdir -p "$S/w/m2/root/var/lib/stray/.ssh" "$S/w/m2/root/home/stray/.ssh"
    echo key >"$S/w/m2/root/var/lib/stray/.ssh/authorized_keys"; echo key >"$S/w/m2/root/home/stray/.ssh/authorized_keys2"
    rc=$(ns_run m2 ns-job finish-copy job "${FC_ARGS[@]}")
    [ "$rc" = 0 ] && [ ! -s "$S/out/ns-job.keys" ] && ok "finish-copy job: every key under /home and /var, each its own filesystem, is taken" \
        || { bad "finish-copy job: keys under /home and /var on their own filesystems: exit $rc"; sed 's/^/      | /' "$S/out/ns-job.keys"; tail -n 5 "$S/out/ns-job.txt" | sed 's/^/      | /'; }
else
    bad "unshare --map-root-user --mount does not run here, so the rows of keys on their own filesystems cannot run"
fi

# A folder find cannot read whole makes 2.4 missing, never ok: the scan did not finish.
complete m3; mkdir -p "$S/w/m3/root/home/held"; chmod 000 "$S/w/m3/root/home/held"
rc=$(run_cp m3 parts-unscanned root)
chmod 0755 "$S/w/m3/root/home/held"
[ "$rc" = 1 ] && grep -qE '^2\.4 +missing +every authorized key, .*which find could not read whole among them$' "$S/out/parts-unscanned.txt" \
    && ok "check-parts 2.4: a folder find cannot read whole is missing, never read as no key" \
    || { bad "check-parts 2.4: a scan that did not finish: exit $rc"; grep -E '^2\.4 ' "$S/out/parts-unscanned.txt" | sed 's/^/      | /'; }
# The same for 2.25's reading of /etc/skel against its packages. 2.4's scan of the root
# meets the folder too, so 2.25's line is read alone.
complete m5; mkdir -p "$S/w/m5/root/etc/skel/held"; chmod 000 "$S/w/m5/root/etc/skel/held"
rc=$(run_cp m5 parts-skel-unscanned root)
chmod 0755 "$S/w/m5/root/etc/skel/held"
[ "$rc" = 1 ] && grep -qE '^2\.25 +missing +.*/etc/skel read against its packages, but find could not read it whole' "$S/out/parts-skel-unscanned.txt" \
    && ok "check-parts 2.25: a /etc/skel folder find cannot read whole is missing, never read as unchanged" \
    || { bad "check-parts 2.25: a /etc/skel scan that did not finish: exit $rc"; grep -E '^2\.25 ' "$S/out/parts-skel-unscanned.txt" | sed 's/^/      | /'; }
# A /home that is a link is no copy of the target: 2.25 names it. The homes read through
# it, so 2.25's line is read alone.
complete m6; mkdir -p "$S/w/m6/root/srv"; mv "$S/w/m6/root/home" "$S/w/m6/root/srv/home"; ln -s srv/home "$S/w/m6/root/home"
rc=$(run_cp m6 parts-home-link root)
[ "$rc" = 1 ] && grep -qE '^2\.25 +missing +.*/home a real folder, but it is a link to srv/home' "$S/out/parts-home-link.txt" \
    && ok "check-parts 2.25: a /home that is a link is missing" \
    || { bad "check-parts 2.25: a /home that is a link: exit $rc"; grep -E '^2\.25 ' "$S/out/parts-home-link.txt" | sed 's/^/      | /'; }

# ---------------------------------------------------------------- the driver's anchor check
# perturb-make.sh refuses a row whose text to change does not stand exactly once, by name,
# before any row runs: in a copy where one row's text stands twice, its check names that
# row and the count, and no row is run.
mkdir -p "$S/anchors" && cp -rp "$ROOT"/{walk,tests,make} "$S/anchors/"
printf '# %s\n' '[ "$#" = 5 ] || usage' >>"$S/anchors/make/finish-copy"
said=$(PERTURB_ANCHORS_ONLY=1 bash "$S/anchors/tests/perturb-make.sh" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qxF 'STALE    fc takes four words: its text to change stands 2 times in make/finish-copy' <<<"$said" \
    && ! grep -qE '^(CAUGHT|MISSED|NOT RUN) ' <<<"$said"; then
    ok "perturb-make.sh: a row whose text to change stands twice is refused by name, and no row runs"
else bad "perturb-make.sh: a row standing twice: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
# The same in an ordinary run of that row, which refuses before it, so no row runs: a run
# past the bound would be the row running.
said=$(timeout 120 bash "$S/anchors/tests/perturb-make.sh" "fc takes four words" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qxF 'STALE    fc takes four words: its text to change stands 2 times in make/finish-copy' <<<"$said" \
    && ! grep -qE '^(CAUGHT|MISSED|NOT RUN) ' <<<"$said"; then
    ok "perturb-make.sh: an ordinary run of a row whose text stands twice refuses before any row runs"
else bad "perturb-make.sh: an ordinary run of a stale row: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
# A NAME no row has is refused, never read as zero rows checked.
said=$(PERTURB_ANCHORS_ONLY=1 bash "$S/anchors/tests/perturb-make.sh" "no such row" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qxF 'STALE    no such row: no row has that name' <<<"$said"; then
    ok "perturb-make.sh: a row name no row has is refused by name"
else bad "perturb-make.sh: a row name no row has: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
# A row the cap ends is its own outcome, not judged, apart from the misses, and the run
# still fails. In a copy whose suite is a stand-in and whose cap is one second, a row whose
# suite runs past the cap is not judged, and one whose suite ends on its own is missed.
mkdir -p "$S/cap" && cp -rp "$ROOT"/{walk,tests,make} "$S/cap/"
sed -i 's/^CAP=.*/CAP=1/' "$S/cap/tests/perturb-make.sh"
echo 'sleep 30' >"$S/cap/tests/test-make.sh"
said=$(timeout 120 bash "$S/cap/tests/perturb-make.sh" "an account at uid 0 passes" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qE '^NOT JUDGED   an account at uid 0 passes \(the cap of 1 s ended it; its output kept in ' <<<"$said" \
    && grep -qxF '== 1 run, 0 missed or not run, 1 not judged' <<<"$said" && ! grep -qE '^(CAUGHT|MISSED) ' <<<"$said"; then
    ok "perturb-make.sh: a row the cap ends is not judged, apart from the misses, and the run fails"
else bad "perturb-make.sh: a row the cap ends: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
: >"$S/cap/tests/test-make.sh"
said=$(timeout 120 bash "$S/cap/tests/perturb-make.sh" "an account at uid 0 passes" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qE '^MISSED   an account at uid 0 passes \(exit 0' <<<"$said" && grep -qxF '== 1 run, 1 missed or not run, 0 not judged' <<<"$said"; then
    ok "perturb-make.sh: a row whose suite ends on its own without the catch is missed"
else bad "perturb-make.sh: a row that is missed: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi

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
    { sed '/^P=(/,$d' "$ROOT/tests/perturb-make.sh"
      echo 'P=('
      for ((i = 1; i <= $1; i++)); do
          echo "row $i" >>"$SD/walk/stand"
          printf ' "row %s@@walk/stand@@row %s@@ran %s@@want %s."\n' "$i" "$i" "$i" "$i"
      done
      echo ')'
      sed -n '/^# \*\*Every row/,$p' "$ROOT/tests/perturb-make.sh"; } >"$SD/tests/perturb-make.sh"
    [ -z "${2:-}" ] || sed -i "s/^CAP=.*/CAP=$2/" "$SD/tests/perturb-make.sh"
    [ -z "${3:-}" ] || sed -i "s/^CAP_BESIDE=.*/CAP_BESIDE=$3/" "$SD/tests/perturb-make.sh"
}
cat >"$SD/tests/test-make.sh" <<'EOF'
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
side_run() { said=$(env "$@" timeout 120 bash "$SD/tests/perturb-make.sh" 2>&1); rc=$?; said=$(sed 's/kept in [^)]*)/kept in X)/' <<<"$said"); }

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
MISSED   row 2 (exit 1, its output kept in X)
         FAIL  the text of row 2
         == 3 checks, 1 wrong
CAUGHT   row 3: FAIL  want 3.
CAUGHT   row 4: FAIL  want 4.
CAUGHT   row 5: FAIL  want 5.
== 5 run, 1 missed or not run, 0 not judged'
[ "$rc" = 1 ] && [ "$said" = "$want" ] \
    && ok "perturb-make.sh: side by side, the lines come in the rows' order, a missed row's text under its own" \
    || { bad "perturb-make.sh: rows side by side: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }
[ "$(sort -n "$SL/seen" | tail -n 1)" = 3 ] \
    && ok "perturb-make.sh: JOBS=3 runs three rows at once and never more" \
    || bad "perturb-make.sh: JOBS=3: rows seen at once: $(tr '\n' ' ' <"$SL/seen")"
[ "$(sort -u "$SL/jobs")" = unset ] \
    && ok "perturb-make.sh: a row's suite is not given JOBS" \
    || bad "perturb-make.sh: a row's suite was given JOBS: $(sort -u "$SL/jobs" | tr '\n' ' ')"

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
    && ok "perturb-make.sh: a row the cap ends beside others runs again alone, after them, and that verdict counts, and beside others the cap is the longer one" \
    || { bad "perturb-make.sh: a capped row run again: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }
# One row at a time, the cap's verdict stands and the row runs once.
side 2 2
echo '[ "$n" = 1 ] || sleep 60; caught' >"$SL/plan"
side_run JOBS=1
want='CAUGHT   row 1: FAIL  want 1.
NOT JUDGED   row 2 (the cap of 2 s ended it; its output kept in X)
== 2 run, 0 missed or not run, 1 not judged'
[ "$rc" = 1 ] && [ "$said" = "$want" ] && [ "$(tr '\n' ' ' <"$SL/ran")" = '1 2 ' ] \
    && ok "perturb-make.sh: with JOBS=1 a row the cap ends is not run again" \
    || { bad "perturb-make.sh: a capped row at JOBS=1: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }

# A row that plants nothing wants a suite that passes, and one that fails there is missed,
# whatever it says.
side 2
sed -i 's/@@want [12]\."$/@@-"/' "$SD/tests/perturb-make.sh"
echo '[ "$n" = 1 ] && exit 0; echo "FAIL  - of row 2"; echo "== 3 checks, 1 wrong"; exit 1' >"$SL/plan"
side_run JOBS=1
want='SOUND    row 1: the suite passes in a copy
MISSED   row 2 (exit 1, its output kept in X)
         FAIL  - of row 2
         == 3 checks, 1 wrong
== 2 run, 1 missed or not run, 0 not judged'
[ "$rc" = 1 ] && [ "$said" = "$want" ] \
    && ok "perturb-make.sh: a row that plants nothing passes with its suite, and is missed where that fails" \
    || { bad "perturb-make.sh: a row that plants nothing: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }

# A JOBS that is no whole number from 1 to 16 is refused by name, and no row runs.
side 2
echo caught >"$SL/plan"
wrong=
for v in 0 17 x '' 01 -1 '2 '; do
    said=$(JOBS=$v timeout 30 bash "$SD/tests/perturb-make.sh" 2>&1); rc=$?
    [ "$rc" = 2 ] && [ "$said" = "REFUSED  JOBS is '$v', and it takes a whole number from 1 to 16, so no row runs" ] \
        && [ ! -e "$SL/ran" ] || wrong+=" '$v'(exit $rc)"
done
side_run JOBS=16
[ "$rc" = 0 ] || wrong+=" 16(exit $rc)"
[ -z "$wrong" ] && ok "perturb-make.sh: a JOBS outside 1 to 16 is refused by name before any row runs" \
    || bad "perturb-make.sh: JOBS read wrongly:$wrong"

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
    JOBS=3 bash "$SD/tests/perturb-make.sh" >"$SL/said" 2>&1 &
    d=$!
    set +m
    for ((i = 0; i < 200; i++)); do [ -e "$SL/up.1" ] && [ -e "$SL/up.2" ] && [ -e "$SL/up.3" ] && break; sleep 0.1; done
    kill -s "$2" -- "$3$d"
    for ((i = 0; i < 300; i++)); do kill -0 "$d" 2>/dev/null || break; sleep 0.1; done
    kill -KILL "$d" 2>/dev/null
    wait "$d"; rc=$?
    left=$(side_left)
    [ "$rc" = "$4" ] && [ -z "$left" ] && [ -e "$SL/asked.1" ] && [ -e "$SL/asked.2" ] && [ -e "$SL/asked.3" ] && [ ! -e "$SL/up.4" ] \
        && ok "perturb-make.sh: $1 ends every row that runs, leaving no process and no copy" \
        || { bad "perturb-make.sh: $1: exit $rc, left:$left, rows asked to end: $(cd "$SL" && echo asked.*)"; head -n 5 "$SL/said" | sed 's/^/      | /'; }
}
side_end "a termination" TERM '' 143
side_end "a terminal's interrupt" INT - 130
# The same where the reader of the lines has gone: the first line cannot be printed.
side 3
{ echo 'if [ "$n" = 1 ]; then await "$L/up.2"; await "$L/go"; caught; fi'; cat "$SD/hold"; } >"$SL/plan"
JOBS=2 timeout 60 bash "$SD/tests/perturb-make.sh" 2>/dev/null | { for ((i = 0; i < 200; i++)); do [ -e "$SL/up.2" ] && break; sleep 0.1; done; exec <&-; : >"$SL/go"; }
rc=${PIPESTATUS[0]}
left=$(side_left)
[ "$rc" = 141 ] && [ -z "$left" ] \
    && ok "perturb-make.sh: a closed output ends every row that runs, leaving no process and no copy" \
    || bad "perturb-make.sh: a closed output: exit $rc, left:$left"

# ---------------------------------------------------------------- the guard and the tripwire
if [ -s "$S/guard.log" ]; then bad "a call reached the guard: $(head -n 3 "$S/guard.log" | tr '\n' ' ')"; else ok "no call slipped past a stand-in"; fi
[ "$(trips)" = "$TRIPS_BEFORE" ] && ok "the tripwire was not reached" || bad "the tripwire was reached"
echo "== $N checks, $FAILS wrong"
[ "$FAILS" = 0 ]
