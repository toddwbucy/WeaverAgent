#!/usr/bin/env bash
# Takes one agent off an agent appliance, by root, and leaves everything else standing:
# the stack, the stack's record, every other agent and the machine's own accounts, the
# two connector accounts among them. It plans by default and acts with --apply.
#
#   take-down.sh --agent NAME --archive DIR [--admin PATH] [--apply]
#
# It follows `deploy/HowToDeployANewAgent.md` section 7 ("Taking an agent down") step
# for step, in its order, after two steps of its own: the reads, and the agent's pieces
# archived as root into DIR before anything is removed. `decommission.sh` is not used:
# it takes every agent, the stack and every `weaver-` account off the machine.
#
#  1. Read before anything: admin's `show` must name the agent unloaded with no
#     constituent. No other root's territory may lie inside a folder this removes. The stack record's `agent-directory` and `coordination-root` and the
#     root's `territory` key are read, and the territory must be the agent's own,
#     <agent-directory>/NAME/weaver-NAME. A per-agent connector account,
#     weaver-NAME-admincon, that an earlier create-agent.sh laid, refuses: this
#     take-down removes no connector account.
#  2. The archive: DIR made by root 0700, then one tar, written by root under umask 077,
#     of the agent's sudo rule, its root, its own folder, its territory and its home,
#     listed back.
#  3. The sudo rule /etc/sudoers.d/weaver-NAME.
#  4. The root <admin base>/NAME/, which ends the admission.
#  5. The agent's own folder /etc/weaver/NAME/, with any loop folder in it.
#  6. The run and runtime directories, <coordination-root>/weaver.run/NAME/ and
#     <coordination-root>/weaver-NAME/.
#  7. The territory.
#  8. The agent's /tmp entries, chosen by owner among its accounts, never by name alone.
#  9. The home's quota limit, where the drive keeps project quotas and the agent's
#     folder carries the agent's uid as its project, and shell-con's project limits,
#     which admin's load sets on its account's uid, where the drive keeps
#     project quotas and that account stands.
# 10. The accounts: weaver-NAME with its home, weaver-NAME-state, and weaver-NAME-shellcon
#     and weaver-NAME-relay where each stands (shell-con's only by create-agent.sh's
#     --shell-con, the operator's approval of 2026-12-22).
# 11. The groups: weaver-NAME, -state, -admin and -gate, which the gate connector joins
#     as a supplementary member, so groupdel takes it, and -shellcon and -trace where each
#     stands.
#     The relay account and the trace group stand only for an agent laid before the
#     trace streamed to Weaver Web; each is removed by name where it stands and skipped
#     where it does not, as decommission.sh's sweep takes them.
# 12. The agent's folder <agent-directory>/NAME/, by rmdir, so it must stand empty.
#
# Each folder is removed with --one-file-system, so a mount inside it is left and the
# step stops. Every apply step is unmeasured on the build machine: only the plan and the refusals
# before any step are tested (test_take_down.py). A failed step stops at once and says
# which, and what was removed before it stays removed: read the plan, then finish by
# hand by the runbook's section 7.
set -uo pipefail

die() { printf 'take-down: %s\n' "$*" >&2; exit 2; }

NAME= ARCHIVE= APPLY=0
ADMIN=/opt/weaver/bin/weaver-admin
while [ $# -gt 0 ]; do
    case $1 in
        --agent)   [ $# -ge 2 ] || die "--agent needs a name"; NAME=$2; shift ;;
        --archive) [ $# -ge 2 ] || die "--archive needs a folder"; ARCHIVE=$2; shift ;;
        --admin)   [ $# -ge 2 ] || die "--admin needs a path"; ADMIN=$2; shift ;;
        --apply)   APPLY=1 ;;
        *)         die "unknown argument: $1" ;;
    esac
    shift
done
# create-agent.sh's name rule, and its reserved names: a name that is a connector's or a
# config base's would make the accounts and paths below the machine's own.
[[ "$NAME" =~ ^[a-z][a-z0-9]{1,15}$ ]] || die "--agent is an agent's name, a lowercase letter then 1 to 15 lowercase letters or digits: '$NAME'"
case $NAME in
    gatecon|admincon|admin*|stack) die "'$NAME' is reserved, and no agent takes it: the accounts and paths of that name are the machine's" ;;
esac
[ -n "$ARCHIVE" ] || die "--archive is required"
case $ARCHIVE in /*) ;; *) die "--archive is an absolute path: '$ARCHIVE'" ;; esac

BASE=${WEAVER_ADMIN_CONFIG:-/etc/weaver/admin}
STACK=${WEAVER_STACK_RECORD:-/etc/weaver/stack}
OWN=/etc/weaver/$NAME
SUDO_RULE=/etc/sudoers.d/weaver-$NAME
# The -relay account and the -trace group are an earlier agent's, removed where they stand.
ACCOUNTS=("weaver-$NAME" "weaver-$NAME-state" "weaver-$NAME-shellcon" "weaver-$NAME-relay")
GROUPS_OF=("weaver-$NAME" "weaver-$NAME-state" "weaver-$NAME-shellcon" "weaver-$NAME-trace" "weaver-$NAME-admin" "weaver-$NAME-gate")

STEP=0
step() { STEP=$((STEP + 1)); printf '\n== step %d: %s\n' "$STEP" "$*"; }
shown() { printf '+'; printf ' %q' "$@"; printf '\n'; }
act() { shown "$@"; [ "$APPLY" = 1 ] || return 0; "$@" || stop "$*"; }
stop() {
    printf '\nSTOPPED at step %d: %s failed. What the steps before it removed stays removed: finish by hand by deploy/HowToDeployANewAgent.md section 7\n' "$STEP" "$*"
    exit 1
}

# held_root PATH: PATH is root's and written by no group and no other.
held_root() {
    local uid mode
    read -r uid mode < <(stat -c '%u %a' -- "$1" 2>/dev/null) || return 1
    [ "$uid" = 0 ] && (( (8#$mode & 8#022) == 0 ))
}
key() {  # key FILE: the value of a one-line record file, trimmed
    local v
    v=$(cat -- "$1" 2>/dev/null) || return 1
    v=$(printf '%s' "$v" | tr -d '[:space:]')
    [ -n "$v" ] && printf '%s' "$v"
}

printf 'take-down of agent %s, archive %s: %s\n' "$NAME" "$ARCHIVE" \
    "$([ "$APPLY" = 1 ] && echo acting || echo 'plan only (--apply acts)')"
if [ "$APPLY" = 1 ]; then
    [ "$(id -u)" = 0 ] || die "--apply is root's, the operator on an agent appliance"
fi

# ------------------------------------------------------------------ 1, the reads
step "read the agent's state and its paths, before anything is touched"
if getent passwd "weaver-$NAME-admincon" >/dev/null 2>&1; then
    die "weaver-$NAME-admincon stands, a per-agent connector an earlier create-agent.sh laid: this take-down removes no connector account, so take this agent down by hand (deploy/HowToDeployANewAgent.md section 7)"
fi
[ ! -e "$ARCHIVE" ] && [ ! -L "$ARCHIVE" ] || die "$ARCHIVE stands: the archive is a folder of its own"
AGENT_DIR='<agent-directory>' COORD='<coordination-root>' TERRITORY='<territory>'
if [ -d "$STACK" ]; then
    AGENT_DIR=$(key "$STACK/agent-directory") || die "the stack record $STACK names no agent-directory"
    COORD=$(key "$STACK/coordination-root") || die "the stack record $STACK names no coordination-root"
    case $AGENT_DIR in /*) ;; *) die "the stack record names a path that is not absolute: '$AGENT_DIR'" ;; esac
    # **The territory is compared with the canonical folder**, which create-agent.sh
    # builds it from (realpath -e), so a record written through a link or with a
    # trailing slash names the same folder. A plan on a machine without it reads it
    # lexically.
    if resolved=$(realpath -e -- "$AGENT_DIR" 2>/dev/null); then
        AGENT_DIR=$resolved
    elif [ "$APPLY" = 1 ]; then
        die "the stack record's agent-directory $AGENT_DIR does not resolve"
    else
        AGENT_DIR=$(realpath -m -- "$AGENT_DIR")
    fi
elif [ "$APPLY" = 1 ]; then
    die "no stack record at $STACK"
fi
if [ -e "$BASE/$NAME" ]; then
    TERRITORY=$(key "$BASE/$NAME/territory") || die "the root $BASE/$NAME names no territory"
    [ "$TERRITORY" = "$AGENT_DIR/$NAME/weaver-$NAME" ] \
        || die "the root's territory $TERRITORY is not the agent's own, $AGENT_DIR/$NAME/weaver-$NAME: this take-down touches no path outside that one agent's"
elif [ "$APPLY" = 1 ]; then
    die "no root at $BASE/$NAME: no agent $NAME is admitted here"
fi
for p in "$AGENT_DIR" "$COORD"; do
    case $p in /*|'<'*) ;; *) die "the stack record names a path that is not absolute: '$p'" ;; esac
done
RUN_DIR=$COORD/weaver.run/$NAME RUNTIME_DIR=$COORD/weaver-$NAME FOLDER=$AGENT_DIR/$NAME
HOME_DIR=$FOLDER/home
# **The agent's home is archived, and step 10 removes it with the account**, so the
# account's home must be the layout's, <agent-directory>/NAME/home, and nothing else.
if home=$(getent passwd "weaver-$NAME" 2>/dev/null | cut -d: -f6) && [ -n "$home" ] && [[ $FOLDER == /* ]]; then
    [ "$home" = "$HOME_DIR" ] \
        || die "weaver-$NAME's home is $home, not the agent's own $HOME_DIR: userdel -r would remove it, so take this agent down by hand"
fi
# **weaver-NAME-shellcon goes only where it is this agent's shell-con** (review of #882): an
# older agent named NAME-shellcon, laid before the name rule refused the suffix, owns an
# account of the same name. shell-con's account is laid with a no-login shell, its own
# group as its primary group and no home; an agent's has the same shell and group and
# its home in its folder under the agent directory. So shell-con's account whose shell
# admits a login, whose primary group is not its own, or whose home lies under the
# agent directory refuses before anything is touched, and so does an admin root named
# NAME-shellcon.
if shell_con_line=$(getent passwd "weaver-$NAME-shellcon" 2>/dev/null) && [ -n "$shell_con_line" ]; then
    IFS=: read -r _ _ _ shell_con_gid _ shell_con_home shell_con_shell <<<"$shell_con_line"
    shell_con_group=$(getent group "weaver-$NAME-shellcon" 2>/dev/null | cut -d: -f3)
    case $shell_con_shell in
        /usr/sbin/nologin|/sbin/nologin|/usr/bin/false|/bin/false) ;;
        *) die "weaver-$NAME-shellcon has the login shell $shell_con_shell, not shell-con's: it may be another agent's account, so take it down by hand" ;;
    esac
    [ -n "$shell_con_group" ] && [ "$shell_con_gid" = "$shell_con_group" ] \
        || die "weaver-$NAME-shellcon's primary group (gid $shell_con_gid) is not its own group weaver-$NAME-shellcon, not shell-con's: take it down by hand"
    case $AGENT_DIR in
        /*) case $shell_con_home in
                "$AGENT_DIR"/*) die "weaver-$NAME-shellcon's home $shell_con_home lies under the agent directory, the shape of an agent's account (an agent named $NAME-shellcon), not shell-con's: take it down by hand" ;;
            esac ;;
    esac
    [ ! -e "$BASE/$NAME-shellcon" ] \
        || die "the admin root $BASE/$NAME-shellcon stands, so weaver-$NAME-shellcon is the account of an agent named $NAME-shellcon, not $NAME's shell-con: take that agent down first"
fi
# **No other agent's territory lies inside a folder this take-down removes**, as
# decommission.sh refuses a target that spans a base: every other root under the admin
# base is read, and a territory it names inside the agent's folder, its root, its own
# folder, its run directories or its territory refuses before anything is touched.
if [ -d "$BASE" ]; then
    for other in "$BASE"/*; do
        [ "${other##*/}" != "$NAME" ] && [ -f "$other/territory" ] || continue
        theirs=$(key "$other/territory") || continue
        theirs=$(realpath -m -- "$theirs")
        for removed in "$FOLDER" "$BASE/$NAME" "$OWN" "$RUN_DIR" "$RUNTIME_DIR" "$TERRITORY"; do
            case $removed in /*) ;; *) continue ;; esac
            removed=$(realpath -m -- "$removed")
            case $theirs in
                "$removed"|"$removed"/*) die "the root $other names the territory $theirs, inside $removed, which this take-down removes: take that agent down first, or by hand" ;;
            esac
        done
    done
fi
# **The archive lies inside no folder this take-down removes** (review of #655), judged
# by canonical path as the territories above are, so an archive named through a link or
# a `..` is judged where it lands, and step 3 to 7's removals never take the archive
# step 2 wrote.
archive=$(realpath -m -- "$ARCHIVE")
for removed in "$FOLDER" "$BASE/$NAME" "$OWN" "$RUN_DIR" "$RUNTIME_DIR" "$TERRITORY" "$SUDO_RULE"; do
    case $removed in /*) ;; *) continue ;; esac
    removed=$(realpath -m -- "$removed")
    case $archive in
        "$removed"|"$removed"/*) die "the archive $ARCHIVE lies at $archive, inside $removed, which this take-down removes: name a folder outside the agent's paths" ;;
    esac
done
if [ "$APPLY" = 1 ]; then
    for p in "$STACK" "$STACK/agent-directory" "$STACK/coordination-root" "$BASE" "$BASE/$NAME" "$BASE/$NAME/territory"; do
        held_root "$p" || die "$p is not held by root alone, and this step acts on the paths it names"
    done
fi
shown "$ADMIN" show "$NAME"
printf '   must answer state unloaded, with no constituent\n'
if [ "$APPLY" = 1 ]; then
    said=$(WEAVER_ADMIN_CONFIG="$BASE" "$ADMIN" show "$NAME" 2>&1 | tail -n 1)
    printf '%s\n' "$said"
    python3 -I -c '
import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
sys.exit(0 if isinstance(d, dict) and d.get("kind") == "state" and d.get("state") == "unloaded" and not d.get("constituents") else 1)
' "$said" || die "show does not name $NAME unloaded with no constituent: unload it first, and take nothing down while it runs or is in transition"
fi

# ------------------------------------------------------------------ 2, the archive
step "archive the agent's pieces into $ARCHIVE, as root, before anything is removed"
TAR=$ARCHIVE/agent-$NAME.tar
shown install -d -o root -g root -m 0700 "$ARCHIVE"
shown tar --create --file "$TAR" --numeric-owner --acls --xattrs -C / "${SUDO_RULE#/}" "${BASE#/}/$NAME" "${OWN#/}" "${TERRITORY#/}" "${HOME_DIR#/}"
printf '   each piece where it stands, under umask 077; then listed back, and its sha256 written beside it\n'
if [ "$APPLY" = 1 ]; then
    install -d -o root -g root -m 0700 "$ARCHIVE" || stop "the archive's folder"
    pieces=()
    for p in "$SUDO_RULE" "$BASE/$NAME" "$OWN" "$TERRITORY" "$HOME_DIR"; do
        [ -e "$p" ] && pieces+=("${p#/}")
    done
    (umask 077 && tar --create --file "$TAR" --numeric-owner --acls --xattrs -C / "${pieces[@]}") || stop "the archive"
    tar --list --file "$TAR" >"$ARCHIVE/agent-$NAME.list" || stop "the archive's listing"
    grep -q "^${TERRITORY#/}/" "$ARCHIVE/agent-$NAME.list" || stop "the archive holds no territory"
    (cd "$ARCHIVE" && sha256sum "agent-$NAME.tar" >SHA256SUMS) || stop "the archive's sum"
fi

# ------------------------------------------------------------------ 3 to 7, the paths
step "remove the sudo rule, so the connector can run nothing more on the agent"
act rm -f -- "$SUDO_RULE"
step "remove the root, which ends the admission"
act rm -rf --one-file-system -- "$BASE/$NAME"
step "remove the agent's own folder, with any loop folder in it"
act rm -rf --one-file-system -- "$OWN"
step "remove the run and runtime directories"
act rm -rf --one-file-system -- "$RUN_DIR" "$RUNTIME_DIR"
step "remove the territory"
act rm -rf --one-file-system -- "$TERRITORY"

# ------------------------------------------------------------------ 8, /tmp
step "remove the agent's /tmp entries, chosen by owner among its accounts"
for u in "${ACCOUNTS[@]}"; do
    shown find /tmp -mindepth 1 -maxdepth 1 '(' -name 'weaver-*' -o -name 'torchinductor_weaver-*' ')' -user "$u" -exec rm -rf --one-file-system -- '{}' +
    [ "$APPLY" = 1 ] || continue
    getent passwd "$u" >/dev/null || continue
    find /tmp -mindepth 1 -maxdepth 1 \( -name 'weaver-*' -o -name 'torchinductor_weaver-*' \) -user "$u" \
        -exec rm -rf --one-file-system -- {} + || stop "the /tmp entries of $u"
done

# ------------------------------------------------------------------ 9, the quota
step "the home's quota limit, where the agent's folder carries its uid as its project"
printf '   read: findmnt -n -o OPTIONS,TARGET --target %s, and lsattr -pd %s\n' "$FOLDER" "$FOLDER"
printf '   where the drive keeps prjquota and the mark is the uid of weaver-%s: setquota -P <uid> 0 0 0 0 <mount point>\n' "$NAME"
if [ "$APPLY" = 1 ] && [ -d "$FOLDER" ]; then
    uid=$(getent passwd "weaver-$NAME" | cut -d: -f3)
    options=$(findmnt -n -o OPTIONS --target "$FOLDER") && mount_point=$(findmnt -n -o TARGET --target "$FOLDER") \
        || stop "the mount of $FOLDER cannot be read (findmnt)"
    if [ -n "$uid" ] && [[ ",$options," == *,prjquota,* ]]; then
        read -r marked _ < <(lsattr -pd -- "$FOLDER" 2>/dev/null) && [[ "$marked" =~ ^[0-9]+$ ]] \
            || stop "the mark of $FOLDER cannot be read (lsattr)"
        if [ "$marked" = "$uid" ]; then
            shown setquota -P "$uid" 0 0 0 0 "$mount_point"
            setquota -P "$uid" 0 0 0 0 "$mount_point" || stop "setquota"
        else
            printf '   the folder carries project %s, not the uid %s: no cap of this agent stands\n' "$marked" "$uid"
        fi
    else
        printf '   no project quota on %s, or no account: no cap stands\n' "$mount_point"
    fi
fi
# shell-con's project is its account's uid, on the agent folder's drive, which admin's
# load set limits on; both are root's facts, so nothing is read off shell-con's folder.
printf '   where the drive keeps prjquota and weaver-%s-shellcon stands: setquota -P <its uid> 0 0 0 0 <mount point>\n' "$NAME"
if [ "$APPLY" = 1 ] && [ -d "$FOLDER" ]; then
    shell_con_uid=$(getent passwd "weaver-$NAME-shellcon" | cut -d: -f3)
    if [ -n "$shell_con_uid" ] && [[ ",$options," == *,prjquota,* ]]; then
        shown setquota -P "$shell_con_uid" 0 0 0 0 "$mount_point"
        setquota -P "$shell_con_uid" 0 0 0 0 "$mount_point" || stop "setquota"
    else
        printf '   no project quota on %s, or no shell-con account: no shell-con limit stands\n' "$mount_point"
    fi
fi

# ------------------------------------------------------------------ 10 to 12
step "remove the agent's accounts, the agent's own with its home"
for u in "${ACCOUNTS[@]}"; do
    if [ "$u" = "weaver-$NAME" ]; then flags=(-r); else flags=(); fi
    shown userdel "${flags[@]}" "$u"
    [ "$APPLY" = 1 ] || continue
    getent passwd "$u" >/dev/null || continue
    userdel "${flags[@]}" "$u" || stop "userdel $u"
done
step "remove the agent's groups"
for g in "${GROUPS_OF[@]}"; do
    shown groupdel "$g"
    [ "$APPLY" = 1 ] || continue
    getent group "$g" >/dev/null || continue
    groupdel "$g" || stop "groupdel $g"
done
step "remove the agent's folder, which the steps above emptied"
shown rmdir -- "$FOLDER"
if [ "$APPLY" = 1 ] && [ -e "$FOLDER" ]; then
    rmdir -- "$FOLDER" || stop "the agent's folder $FOLDER does not stand empty"
fi
printf '\ntake-down of agent %s: %s\n' "$NAME" "$([ "$APPLY" = 1 ] && echo done || echo 'planned')"
