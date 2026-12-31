#!/usr/bin/env bash
# Load one agent, judge the load by admin's own answer, check its
# constituents, and unload it.
#
#   sudo deploy/verify-load.sh <agent>            load, read, check, unload
#   sudo deploy/verify-load.sh <agent> --keep     load, read, check, leave it serving
#
# The verify step of update-stack.sh, standing alone so a fresh install and a
# single agent can be checked without a rebuild. Everything it reads is the
# agent's own root, `<admin base>/<agent>/` (WEAVER_ADMIN_CONFIG names the
# base, default /etc/weaver/admin), and the territory that root names, as admin
# reads them: the declaration `agent.toml` there. `weaver-admin`
# itself is taken from the stack record's `prefix` (WEAVER_STACK_RECORD,
# default /etc/weaver/stack), never from a key of the agent's root, which admin
# has not yet judged when this runs it as root. **The load is judged by
# admin's answer** (the operator's ruling of 2026-12-19): the worker's record
# streams to the weaver-admin service and on to Weaver Web, out of this
# script's reach, so the load must answer the idle state and `show` must
# name its constituents, read as JSON, never by admin's exit status alone.
#
# **The constituents are checked as an invoker must check them** (the operator
# contract section 2, toddwbucy/WeaverWeb#15): every pid `show` names after
# the load runs as the agent's or its member's account and sits
# in the agent's cgroup beneath the agent's own scope,
# `/weaver.slice/weaver-<agent>.scope/weaver-<agent>/`, which admin's start
# step asks PID1 for (weaver-admin-Spec 6.1): the member in its
# `constituents/`, the worker in its `worker/run/`. After the unload none of
# them is left, the agent's
# cgroup is gone, and `show` reads unloaded with no constituent. The script
# runs from root's shell, in no scope of its own:
# `sudo "$PWD"/deploy/verify-load.sh <agent>`.
set -euo pipefail

say()  { printf '\n== %s\n' "$*"; }
plan() { printf '   %s\n' "$*"; }
die()  { printf '\nREFUSED: %s\n' "$*" >&2; exit 1; }

# **held_closed PATH: admin's rule for what a root process may trust**, per
# weaver-admin-Spec section 9 (`judge_ancestors`). PATH, resolved to its
# canonical path, and every directory above it up to `/`, must be owned by uid
# 0 and writable by no group or other, unless it is a sticky directory, which
# keeps another principal from renaming an entry it does not own. Fails
# printing the first component that is not so, or the path where it does not
# resolve. Every deploy script carrying it carries this same text.
held_closed() {
  local at owner mode
  at=$(realpath -e -- "$1" 2>/dev/null) || { printf '%s' "$1"; return 1; }
  while :; do
    read -r owner mode < <(stat -c '%u %a' -- "$at" 2>/dev/null) || { printf '%s' "$at"; return 1; }
    if [ "$owner" != 0 ] || { (( 8#$mode & 8#022 )) && ! { [ -d "$at" ] && (( 8#$mode & 8#1000 )); }; }; then
      printf '%s' "$at"; return 1
    fi
    [ "$at" = / ] && return 0
    at=$(dirname -- "$at")
  done
}

[ "$(id -u)" -eq 0 ] || die "run under sudo: admin's verbs are root's"
# **Every drop to the agent's accounts is runuser's** (#590): this script is
# root's, so root's own sudo is never asked, and nothing of root's
# environment reaches the account (account-drop.sh). Each read as an account
# discards its own refusal, so a box without util-linux's runuser and setsid
# is refused here, by name, and one whose runuser cannot drop before the
# first unload.
ROOT_OPERATOR=1
source "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/account-drop.sh"
command -v runuser >/dev/null && command -v setsid >/dev/null \
  || die "runuser or setsid is not on PATH, and the reads as the agent's accounts go through them: install util-linux's"
AGENT=${1:-}; [ -n "$AGENT" ] || die "name the agent"
KEEP=0; [ "${2:-}" = --keep ] && KEEP=1

# The name as admin's own check admits it, so `..` or a slash cannot walk the
# path below out of the base.
[[ "$AGENT" =~ ^[A-Za-z0-9_-]+$ ]] || die "'$AGENT' is not an agent name: ASCII letters, digits, - and _"
ADMIN_BASE=${WEAVER_ADMIN_CONFIG:-/etc/weaver/admin}
ROOT="$ADMIN_BASE/$AGENT"
[ -d "$ROOT" ] || die "no agent root at $ROOT"
# **The program run as root comes from the record and is judged first.** It was
# `$(dirname worker-binary)/weaver-admin`, a key of an agent root admin had not
# yet judged, so a root, key or directory another principal could write chose
# what this script ran as root (Codex on #45). The record's `prefix` names the
# install. The record entry and the binary must each be held closed by admin's
# rule, `held_closed`, before the binary runs.
STACK=${WEAVER_STACK_RECORD:-/etc/weaver/stack}
bad=$(held_closed "$STACK/prefix") || die "the stack record's prefix is not held closed by root: $bad"
# Trimmed at its ends only: a prefix may hold an interior space, and the record
# keeps it as written (Codex on #45).
PREFIX=$(< "$STACK/prefix")
PREFIX=${PREFIX#"${PREFIX%%[![:space:]]*}"}; PREFIX=${PREFIX%"${PREFIX##*[![:space:]]}"}
[ -n "$PREFIX" ] || die "the stack record's prefix is empty"
# Run by the canonical path that is judged, so no link on the written path can be
# re-pointed between the judgment and the exec.
ADMIN=$(realpath -e -- "$PREFIX/bin/weaver-admin" 2>/dev/null) || die "no weaver-admin at $PREFIX/bin/weaver-admin"
[ -f "$ADMIN" ] && [ -x "$ADMIN" ] || die "no weaver-admin at $ADMIN"
bad=$(held_closed "$ADMIN") || die "weaver-admin at $ADMIN is not held closed by root: $bad"
admin() { WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$ADMIN" "$@" 2>&1 || true; }
# **answered_state ANSWER STATE: admin's answer is the state named**, read as
# JSON and never matched as text, as update-stack.sh's reader of the same
# name (the #94 survey's S22, #99 area 2 review K8).
answered_state() {
  python3 -c 'import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
sys.exit(0 if isinstance(d, dict) and d.get("kind") == "state" and d.get("state") == sys.argv[2] else 1)' "$1" "$2"
}

# **answered_validated ANSWER: admin's answer is `validated`**, read as JSON
# by its `kind` and never matched as text: an agent that elects a tool answers
# with `tool_text` beside it (weaver-admin-Spec section 3).
answered_validated() {
  python3 -c 'import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
sys.exit(0 if isinstance(d, dict) and d.get("kind") == "validated" else 1)' "$1"
}

# **Admin judges the root before this script reads anything in it.** It once
# read `agent.toml` as root before admin had judged the root, so a writable
# root or declaration chose what root opened (Codex on #45). `validate` applies admin's root, ancestor
# and entry judgments (Spec section 9), so the root is read only once admin
# answers `validated`, and through admin's judgment rather than a copy of it.
VERDICT=$(admin validate "$AGENT" | tail -1)
answered_validated "$VERDICT" || die "admin does not validate $AGENT, so its root is not read: $VERDICT"
# The territory is the root's key, judged by the validate above, and the
# declaration stands in it (the operator's ruling of 2026-10-07 on #1).
TERRITORY=$(< "$ROOT/territory")
TERRITORY=${TERRITORY#"${TERRITORY%%[![:space:]]*}"}; TERRITORY=${TERRITORY%"${TERRITORY##*[![:space:]]}"}
DECL="$TERRITORY/agent.toml"; [ -f "$DECL" ] || die "no declaration at $DECL"

# **The adapter beside the base**, per the weaver-spu adapter binding
# amendment ADP-5: the binding as declared, `none` where the table is
# omitted. The load's own measurement is in the record, which this script
# does not read.
# Admin validated the declaration above, so a binding it lacks is printed as
# absent rather than refused here.
BINDING=$(python3 -c 'import sys, tomllib
d = tomllib.load(open(sys.argv[1], "rb"))
b = d.get("spu-instruction", {}).get("decoder", {}).get("model-binding", {})
a = b.get("adapter")
print(b.get("artifact", "<no binding declared>"))
print("none" if a is None else "{} sha256 {} scale {} over base blake3 {}".format(
    a["artifact"], a["sha256"], a["scale"], a["base-blake3"]))' "$DECL" 2>/dev/null) \
  || BINDING=$'<unread>\n<unread>'
say "$AGENT"
plan "declaration $DECL"
plan "base        $(sed -n 1p <<<"$BINDING") (declared)"
plan "adapter     $(sed -n 2p <<<"$BINDING") (declared)"
plan "validate    validated"
# **The state member's last words**, beside a load that did not stand. Read as
# the member, whose room it is, never as root: the member can put a link at
# that name, and root's read would follow it anywhere. Admin creates the log
# root:<the member's group> 0640 so the member reads it (#99 area 2 review,
# K12); a read the member is refused prints nothing.
member_said() {
  local st said
  st="$TERRITORY/state/state.log"
  said=$(as_account "weaver-$AGENT-state" tail -n 3 "$st" 2>/dev/null || true)
  [ -n "$said" ] && { plan "the state member last said:"; printf '%s\n' "$said" | sed 's/^/     /'; }
  return 0
}
# **The drop is probed before anything acts** (#590): the reads as the
# agent's accounts discard their own refusal, so a runuser that cannot drop
# is named here rather than read as an empty log or a refused header.
as_account nobody true >/dev/null 2>&1 \
  || die "runuser would not run a command as nobody, with env and true on $DROP_PATH and /proc mounted," \
         "so the reads as the agent's accounts could not be made"
# **The first unload is read from its answer** (#99 area 2 review, K8, the
# sibling of S22): a refused unload leaves a run standing, whose state and
# constituents the checks below would then read as this load's.
SAID=$(admin unload "$AGENT" | tail -1)
answered_state "$SAID" unloaded || die "$AGENT: the unload before the load answered ${SAID:-nothing}, so a load now would not be this script's"
LOADED=$(admin load "$AGENT" | tail -1)
plan "load        $LOADED"
# **And the load's** (N5's class): only the idle state is a load that stands.
if ! answered_state "$LOADED" idle; then
  member_said
  admin unload "$AGENT" >/dev/null
  die "$AGENT: the load answered ${LOADED:-nothing}, not the idle state"
fi
# **The agent's deployment tuple**, the rows of the tuple survey of
# 2026-11-08 (1, 2, 3, 6, 7, 8 and 9) with the state engine and the restore
# save point, printed by `agent_tuple.py` beside this script. Each line ends
# in recorded, derivable, absent or FAULT, and a FAULT unloads the run as any
# failed check here does. Read-only. **The artifact's header is parsed as
# the agent's own account**, the one admission reads it as, never as root;
# the helper's source goes in on standard input because that account cannot
# reach the checkout. The helper is handed no record, so the rows the load
# event carried read absent until Weaver Web exports a run record.
TUPLE_HELPER="$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/agent_tuple.py"
[ -f "$TUPLE_HELPER" ] || { admin unload "$AGENT" >/dev/null; die "$AGENT: no tuple helper at $TUPLE_HELPER, so the run is unloaded"; }
TUPLE_HEADER=$(as_account --stdin "$TUPLE_HELPER" "weaver-$AGENT" python3 -I - header "$(sed -n 1p <<<"$BINDING")" \
  2>/dev/null || true)
[ -n "$TUPLE_HEADER" ] || TUPLE_HEADER='{"refused": "the agent account ran no header read"}'
TUPLE_ARGS=(--declaration "$DECL" --header-json "$TUPLE_HEADER"
  --live-gpus-csv "$(nvidia-smi --query-gpu=pci.bus_id,name,memory.total --format=csv,noheader 2>/dev/null || true)")
# **The hardware half, read at this load and never stored** (the operator's
# rulings of 2026-11-14: one image serves any host's cards). The cards are
# the query above. The driver is nvidia-smi's version, and its library and
# the CUDA runtime files are what the loader resolves for this agent's SPU
# now, with the library path admin hands the worker: the config root's
# `spu-binary` and `library-path` keys, which admin's `validate` above
# judged, and none of the operator's loader variables, as spu_ldd reads
# them at an install (deploy/engine-libraries.sh). Each path is resolved
# once, and the resolved path is both judged and used. Root runs the loader
# only on an SPU, and with a library directory, that admin's rule holds
# closed. Where it cannot, the reason goes to the helper as
# `--live-ldd-unread`, and a runtime file the install recorded is then a
# FAULT, never passed unbound: admin refuses such an SPU at load, so a
# loaded agent showing one is not what was installed.
TUPLE_ARGS+=("--live-driver=$(nvidia-smi --query-gpu=driver_version --format=csv,noheader 2>/dev/null || true)")
trimmed() { local v; v=$(< "$1") || return 1; v=${v#"${v%%[![:space:]]*}"}; printf '%s' "${v%"${v##*[![:space:]]}"}"; }
LDD_ENV=(env -u LD_LIBRARY_PATH -u LD_PRELOAD -u LD_AUDIT -u GLIBC_TUNABLES)
LIVE_UNREAD=""
AGENT_LIBRARY_REAL=""
if ! SPU_PATH=$(trimmed "$ROOT/spu-binary" 2>/dev/null) || [ -z "$SPU_PATH" ]; then
  LIVE_UNREAD="the agent's config root names no spu-binary"
elif ! SPU_REAL=$(realpath -e -- "$SPU_PATH" 2>/dev/null); then
  LIVE_UNREAD="no SPU at $SPU_PATH"
elif ! bad=$(held_closed "$SPU_REAL"); then
  LIVE_UNREAD="the SPU at $SPU_REAL is not held closed by root at $bad"
elif [ -e "$ROOT/library-path" ] || [ -L "$ROOT/library-path" ]; then
  if ! AGENT_LIBRARY=$(trimmed "$ROOT/library-path" 2>/dev/null) || [ -z "$AGENT_LIBRARY" ]; then
    LIVE_UNREAD="the agent's library-path does not read"
  elif ! AGENT_LIBRARY_REAL=$(realpath -e -- "$AGENT_LIBRARY" 2>/dev/null); then
    LIVE_UNREAD="no library directory at $AGENT_LIBRARY"
  elif ! bad=$(held_closed "$AGENT_LIBRARY_REAL"); then
    LIVE_UNREAD="the agent's library path $AGENT_LIBRARY_REAL is not held closed by root at $bad"
  else
    LDD_ENV+=(LD_LIBRARY_PATH="$AGENT_LIBRARY_REAL")
  fi
fi
if [ -z "$LIVE_UNREAD" ]; then
  LIVE_LDD=$("${LDD_ENV[@]}" ldd "$SPU_REAL" 2>&1) || LIVE_UNREAD="ldd could not read $SPU_REAL: $(tail -n 1 <<<"$LIVE_LDD")"
fi
if [ -n "$LIVE_UNREAD" ]; then
  TUPLE_ARGS+=("--live-ldd-unread=$LIVE_UNREAD")
else
  TUPLE_ARGS+=("--live-ldd=$LIVE_LDD")
  # **Like for like**: the install read the stack record's SPU with the
  # record's library path. An agent made with `create-agent.sh --spu`, or
  # whose root names another library path, runs something the install did
  # not read, so its runtime files are not bound and the rows say which.
  # The record's keys are trusted only where admin's rule holds them closed,
  # and an untrusted one is a reason the loader's read cannot be bound.
  STACK_SPU_REAL="" STACK_LIBRARY_REAL=""
  if ! bad=$(held_closed "$STACK/spu-binary") || ! STACK_SPU_REAL=$(realpath -e -- "$(trimmed "$STACK/spu-binary")" 2>/dev/null); then
    TUPLE_ARGS+=("--live-ldd-unread=the stack record's spu-binary is not held closed by root or names no file")
  elif { [ -e "$STACK/library-path" ] || [ -L "$STACK/library-path" ]; } \
    && { ! bad=$(held_closed "$STACK/library-path") || ! STACK_LIBRARY_REAL=$(realpath -e -- "$(trimmed "$STACK/library-path")" 2>/dev/null); }; then
    TUPLE_ARGS+=("--live-ldd-unread=the stack record's library-path is not held closed by root or names no directory")
  elif [ "$SPU_REAL" != "$STACK_SPU_REAL" ]; then
    TUPLE_ARGS+=("--runtime-unbound=this agent's SPU is $SPU_REAL, not the installed $STACK_SPU_REAL whose runtime the install tuple recorded")
  elif [ "$AGENT_LIBRARY_REAL" != "$STACK_LIBRARY_REAL" ]; then
    TUPLE_ARGS+=("--runtime-unbound=this agent's library path is ${AGENT_LIBRARY_REAL:-none}, not ${STACK_LIBRARY_REAL:-none}, which the install read with")
  fi
fi
# **The box side is the stack record's install tuple**, written by
# install-tuple.sh at each install. It is trusted only where admin's rule
# holds it closed, as the record's `prefix` is above; an entry another
# principal could write is named as a FAULT rather than read. A record with no
# install tuple prints the box side as absent.
if [ -e "$STACK/install-tuple" ] || [ -L "$STACK/install-tuple" ]; then
  if bad=$(held_closed "$STACK/install-tuple"); then
    TUPLE_ARGS+=(--install-tuple "$STACK/install-tuple")
  else
    TUPLE_ARGS+=(--install-tuple-unheld "$bad")
  fi
fi
if [ -f "$STACK/library-path" ] && held_closed "$STACK/library-path" >/dev/null; then
  STACK_LIBRARY=$(trimmed "$STACK/library-path")
  TUPLE_ARGS+=(--stack-library-path "$STACK_LIBRARY")
fi
say "$AGENT deployment tuple"
TUPLE_RC=0
python3 -I "$TUPLE_HELPER" rows "${TUPLE_ARGS[@]}" || TUPLE_RC=$?
if [ "$TUPLE_RC" -ne 0 ]; then
  admin unload "$AGENT" >/dev/null
  if [ "$TUPLE_RC" -eq 3 ]; then
    die "$AGENT: the deployment tuple carries a FAULT line, so the run is unloaded"
  fi
  die "$AGENT: the tuple helper failed (status $TUPLE_RC), so the run is unloaded"
fi
# **The constituents, from `show`, judged where they run.** Each is recorded
# by pid and start time, so a pid the kernel reuses after the unload is never
# taken for a constituent that survived it.
SHOWN=$(admin show "$AGENT" | tail -1)
KIND=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1]).get("kind",""))' "$SHOWN" 2>/dev/null || true)
[ "$KIND" = state ] || { admin unload "$AGENT" >/dev/null; die "$AGENT: show answers $SHOWN after the load"; }
mapfile -t PIDS < <(python3 -c 'import json,sys; print("\n".join(str(p) for p in json.loads(sys.argv[1]).get("constituents", [])))' "$SHOWN")
[ ${#PIDS[@]} -gt 0 ] && [ -n "${PIDS[0]}" ] || { admin unload "$AGENT" >/dev/null; die "$AGENT: show names no constituent of a loaded run: $SHOWN"; }
# A process's start time, which with its pid names it uniquely. A zombie, dead
# and awaiting its reaper, answers nothing: it holds no descriptor and no lock.
start_time() {
  local stat
  stat=$(cat "/proc/$1/stat" 2>/dev/null) || return 1
  stat=${stat##*) }
  set -- $stat
  [ "$1" != Z ] || return 1
  printf '%s' "${20}"
}
# **The agent's cgroup, beneath the agent's own scope** (6.1).
AGENT_CGROUP="/sys/fs/cgroup/weaver.slice/weaver-$AGENT.scope/weaver-$AGENT"
# in_leaf PID LEAF: the pid is listed in the leaf's cgroup.procs.
in_leaf() { grep -qx -- "$1" "$AGENT_CGROUP/$2/cgroup.procs" 2>/dev/null; }
declare -A ACCOUNT=()
for who in "weaver-$AGENT" "weaver-$AGENT-state"; do
  uid=$(id -u "$who" 2>/dev/null) && ACCOUNT["$uid"]=$who
done
RECORDED=()
FAULT=""
for pid in "${PIDS[@]}"; do
  st=$(start_time "$pid") || { FAULT="constituent $pid is not running"; break; }
  uid=$(awk '/^Uid:/ {print $2}' "/proc/$pid/status" 2>/dev/null)
  who=${ACCOUNT[$uid]:-}
  [ -n "$who" ] || { FAULT="constituent $pid runs as uid $uid, neither the agent's account nor its member's"; break; }
  if [ "$who" = "weaver-$AGENT" ]; then leaf=worker/run; else leaf=constituents; fi
  in_leaf "$pid" "$leaf" \
    || { FAULT="constituent $pid ($who) is not in $AGENT_CGROUP/$leaf, the agent's cgroup beneath its scope"; break; }
  plan "constituent $pid  $(cat "/proc/$pid/comm" 2>/dev/null)  $who  in $leaf beneath the agent's scope"
  RECORDED+=("$pid:$st")
done
if [ -n "$FAULT" ]; then
  # **A run that failed its verification never stays serving**, `--keep`
  # included, which keeps only a run every check passed (Codex on #79).
  admin unload "$AGENT" >/dev/null
  die "$AGENT: $FAULT, so the run is unloaded"
fi
if [ "$KEEP" -eq 1 ]; then
  plan "left serving; unload it with the unload verb of $(printf '%q' "$ADMIN") as root (deploy/HowToDeployANewAgent.md section 5)"
else
  plan "unload      $(admin unload "$AGENT" | tail -1)"
  # **Nothing of the run is left**: no recorded constituent still stands under
  # its own start time, and `show` reads unloaded with no constituent.
  for entry in "${RECORDED[@]}"; do
    pid=${entry%%:*}
    if [ "$(start_time "$pid" || true)" = "${entry#*:}" ]; then
      die "$AGENT: constituent $pid outlived the unload"
    fi
  done
  [ ! -e "$AGENT_CGROUP" ] || die "$AGENT: the agent's cgroup $AGENT_CGROUP outlived the unload"
  AFTER_SHOW=$(admin show "$AGENT" | tail -1)
  python3 -c 'import json,sys; d=json.loads(sys.argv[1]); sys.exit(0 if d.get("kind")=="state" and d.get("state")=="unloaded" and not d.get("constituents") else 1)' "$AFTER_SHOW" \
    || die "$AGENT: show after the unload answers $AFTER_SHOW"
  plan "after       every constituent gone, the agent's cgroup gone, show unloaded"
fi
say "$AGENT verified"
