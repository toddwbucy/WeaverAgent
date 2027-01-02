#!/usr/bin/env bash
# Bring this box's installed agent stack to the tree's current main.
#
# Box-agnostic: every path is read from the stack record `bootstrap-stack.sh`
# wrote (`/etc/weaver/stack/`, or WEAVER_STACK_RECORD) and from each agent's
# root under the admin base (`/etc/weaver/admin/<agent>/`, or
# WEAVER_ADMIN_CONFIG), rather than written here, so the same script serves
# either seat. The agents are the roots under the base: admin admits an agent
# by its root existing, and this script serves the same set. Each agent's
# declaration is `agent.toml` in the territory its root's `territory` key
# names, root:weaver-<agent>-admin 0640, read as the operator running this
# script past the territory, which the state group passes, through the access
# group (the operator's rulings of 2026-10-07 and 2026-10-08 on #1). An agent
# of an older form is refused by name, never migrated (the operator's ruling of
# 2026-10-08 on #1): it is recreated with create-agent.sh after its take-down
# by HowToDeployANewAgent.md section 7.
#
#   ./deploy/update-stack.sh            plan only; refreshes refs, tests and builds, no install
#   ./deploy/update-stack.sh --install  plan, then install what changed
#   --unload-timeout <s>                how long the install waits on each
#                                       agent's graceful unload (default 300)
#                                       before force-unload joins it
#
# An option that takes a value is given once: a second one is refused before
# anything is read or made, naming both values. `--install` may repeat.
#
# Plan mode writes git refs and build artifacts. On main it also fast-forwards
# HEAD and rewrites the working tree. It invokes no sudo.
# A box with no agent root is updated all the same: there is then nothing to
# unload, reconcile or verify (#39).
# **--install holds every agent out for its window** (#99 area 2 review, R2):
# before any binary is replaced it takes each connector's sudo rule out of
# sudo's reading as `/etc/sudoers.d/.weaver-<agent>.updating` and unloads
# every agent, and it puts the rules back after the verify, or on any
# rollback, refusal or INT, TERM or HUP. Every agent is left unloaded.
# The plan is the point. An install that swaps every binary hides which act
# actually moved, and the campaign's comparability rests on knowing that, so
# this diffs deployed against built and installs only what differs.
# **The closing line is a deployment-tuple fact** (the operator's ruling of
# 2026-11-09): every live run's report cites "the box is at <commit>", so it
# has to be true of everything the commit builds, the engine's shared
# libraries included, and a partial install is a confound in every
# measurement taken on the box afterwards. The libraries are planned and
# installed beside the members, from the output directory cargo names for
# the engine the build just compiled. **A verified install ends with the
# install tuple** (deploy/install-tuple.sh): the box-side half of the
# deployment tuple, printed under `== tuple` and written to the stack record
# as `install-tuple`, so a run's report cites one record of what the box was
# built from. It holds build facts only; the hardware is read at each load.
set -euo pipefail

INSTALL=0
UNLOAD_TIMEOUT=300
SUDO_REFRESH=60
# **An option that takes a value is given once**, judged here for every option
# but the switches, which may repeat, so a new option needs no line of its own.
# The last of two would be taken with no word.
declare -A GIVEN=()
while [ $# -gt 0 ]; do
  case "$1" in
    --install) ;;
    --*)
      if [ $# -ge 2 ]; then
        [ -z "${GIVEN[$1]+given}" ] \
          || { printf 'update-stack.sh: %s\n' "$1 is given twice, ${GIVEN[$1]@Q} and then ${2@Q}, and neither is taken: give it once (a list is one value, comma-separated)" >&2; exit 2; }
        GIVEN[$1]=$2
      fi ;;
  esac
  case $1 in
    --install) INSTALL=1; shift ;;
    --unload-timeout)
      [[ ${2:-} =~ ^[1-9][0-9]*$ ]] \
        || { printf 'update-stack.sh: --unload-timeout takes whole seconds above zero\n' >&2; exit 2; }
      UNLOAD_TIMEOUT=$2; shift 2 ;;
    *) printf 'update-stack.sh: unknown argument: %s\n' "$1" >&2; exit 2 ;;
  esac
done

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ADMIN_BASE=${WEAVER_ADMIN_CONFIG:-/etc/weaver/admin}
STACK=${WEAVER_STACK_RECORD:-/etc/weaver/stack}
cd "$REPO"

say() { printf '\n== %s\n' "$*"; }
die() { printf '\nREFUSED: %s\n' "$*" >&2; exit 1; }

source "$REPO/deploy/retired-python.sh"
source "$REPO/deploy/engine-libraries.sh"
source "$REPO/deploy/install-tuple.sh"
source "$REPO/deploy/loop-grant.sh"
source "$REPO/deploy/admin-service.sh"
source "$REPO/deploy/connectors.sh"
source "$REPO/deploy/selinux.sh"
# **Every drop to an agent's account is the operator's sudo** (#590): this
# script has no root mode, and nothing of the operator's environment reaches
# the account (account-drop.sh). Its one drop, member_said, follows the
# credential --install takes first, on the path that runs admin through
# `sudo -n` as well. The plan
# that verify-lifecycle.sh's root mode runs at step 0 ends before it.
ROOT_OPERATOR=0
source "$REPO/deploy/account-drop.sh"

read_key() { cat "$STACK/$1" 2>/dev/null || true; }

# **An unload is read from admin's answer, never assumed** (the #94 survey's
# S22): since A3.2 an unload can refuse with the run still standing
# (`activity_not_at_rest`, `save_point_not_taken`), or after it ended with
# the marker open, so an exit taken as done would leave a verified agent
# serving or a false reset for the next load. Answers 0 where admin's last
# line is the unloaded state, and names the answer otherwise.
# unload_verified AGENT
# **Admin's cause is kept** (#99 area 2 review, K9): every line before the
# answer, its stderr among them, is relayed to stderr marked as admin's, as
# `admin_answer` relays it, so a refused unload names why.
# **The unload is bounded by the script, the force its fallback** (the
# Planner's ruling of 2026-10-12 on #126): admin's graceful unload has no
# deadline where the declaration sets no bounds (`weaver-admin-Spec` 3.0, the
# bounds), and an install is the operator's choice, made in advance, to end
# the run. The unload runs in the background for UNLOAD_TIMEOUT seconds
# (default 300); past them `force-unload` joins it, the leave turning forced
# with its save point still taken, and the force's answer is the one read.
# Killing the unload instead would leave its leave pending and the force
# unable to join it. Which of the two ended the run is printed.
# **The unload in flight is the script's, not the function's** (Codex on
# #126, round 3): the exit trap concludes it before it restores anything
# (`conclude_pending_unload`), so an INT, TERM or HUP never puts binaries or
# rules back under an agent still leaving. **The record and the unload stand
# together** (Codex on #126, round 5): an INT, TERM or HUP arriving between
# the fork and the runner's record is held, its trap restored and the signal
# raised again once the record is set, so the trap never finds an unload
# running unrecorded; and the record is cleared before its directory is
# removed, so the trap never re-enters a wait whose `done` is gone.
UNLOAD_AGENT=""
UNLOAD_RUNNER=""
UNLOAD_DIR=""
UNLOAD_UNTIL=0
UNLOAD_BOUND=0
UNLOAD_SAID=""
UNLOAD_HOW=""
unload_verified() {
  local said bound=${UNLOAD_TIMEOUT:-300} traps caught=""
  traps=$(trap -p INT TERM HUP)
  trap 'caught=HUP' HUP
  trap 'caught=INT' INT
  trap 'caught=TERM' TERM
  UNLOAD_AGENT=$1
  UNLOAD_DIR=$(mktemp -d) || UNLOAD_DIR=""
  if [ -n "$UNLOAD_DIR" ]; then
    UNLOAD_BOUND=$bound
    UNLOAD_UNTIL=$((SECONDS + bound))
    ( sudo -n WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$BIN_DIR/weaver-admin" unload "$1" >"$UNLOAD_DIR/said" 2>&1 || true
      : >"$UNLOAD_DIR/done" ) &
    UNLOAD_RUNNER=$!
  fi
  # The script's three traps are armed before any call of this function,
  # so the eval sets each one back over its noting trap, never through a
  # default disposition.
  eval "$traps"
  [ -z "$caught" ] || kill -s "$caught" "$$"
  if [ -z "$UNLOAD_DIR" ]; then
    printf '  %s: no directory for the unload could be made, so it was never asked\n' "$1" >&2
    return 1
  fi
  await_unload
  said=$UNLOAD_SAID
  [ -z "$said" ] || printf '%s\n' "$said" | sed '$d' | sed 's/^/  admin: /' >&2
  said=$(printf '%s\n' "$said" | sed -n '$p')
  if answered_state "$said" unloaded; then
    printf '  %s: unloaded by %s\n' "$1" "$UNLOAD_HOW"
    return 0
  fi
  printf '  admin answered the unload of %s: %s\n' "$1" "${said:-nothing}" >&2
  return 1
}

# await_unload: waits on the unload in flight until its bound, then has
# `force-unload` join it; sets UNLOAD_SAID to the answer read (the force's
# where it joined) and UNLOAD_HOW to which ended the run, and clears the
# unload in flight. **A runner gone without `done` is joined at once** (the
# once-over of 2026-10-12): a HUP or TERM to the process group kills the
# background unload before it writes `done`, and the wait would otherwise sit
# out the rest of the bound. **sudo's timestamp is refreshed every
# SUDO_REFRESH seconds of the wait**, since the default bound equals sudo's
# default timestamp timeout and the joining force's `sudo -n` would otherwise
# be refused for a password, read as admin's answer.
await_unload() {
  local dir refreshed=$SECONDS
  while [ ! -e "$UNLOAD_DIR/done" ] && [ "$SECONDS" -lt "$UNLOAD_UNTIL" ] \
    && kill -0 "$UNLOAD_RUNNER" 2>/dev/null; do
    sleep 1
    if [ $((SECONDS - refreshed)) -ge "${SUDO_REFRESH:-60}" ]; then
      sudo -n -v 2>/dev/null || true
      refreshed=$SECONDS
    fi
  done
  if [ -e "$UNLOAD_DIR/done" ]; then
    UNLOAD_HOW=unload
    wait "$UNLOAD_RUNNER" 2>/dev/null || true
    UNLOAD_SAID=$(cat "$UNLOAD_DIR/said")
  else
    if [ "$SECONDS" -lt "$UNLOAD_UNTIL" ]; then
      printf '  %s: the unload ended without answering; force-unload joins it\n' "$UNLOAD_AGENT" >&2
    else
      printf '  %s: the unload passed %ss; force-unload joins it\n' "$UNLOAD_AGENT" "$UNLOAD_BOUND" >&2
    fi
    UNLOAD_HOW=force-unload
    UNLOAD_SAID=$(sudo -n WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$BIN_DIR/weaver-admin" force-unload "$UNLOAD_AGENT" 2>&1) || true
    wait "$UNLOAD_RUNNER" 2>/dev/null || true
    [ ! -s "$UNLOAD_DIR/said" ] || sed 's/^/  admin (the joined unload): /' "$UNLOAD_DIR/said" >&2
  fi
  dir=$UNLOAD_DIR
  UNLOAD_RUNNER=""
  UNLOAD_DIR=""
  rm -rf -- "$dir"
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

# **An exit while an unload runs concludes it first** (Codex on #126, round
# 3): the exit trap's first act, so the restore and the rules wait on the
# agent's leave, within what remains of the unload's bound, then the joining
# force. Nothing in flight, it does nothing.
conclude_pending_unload() {
  [ -n "${UNLOAD_RUNNER:-}" ] || return 0
  printf '  %s: the run is ending with its unload in flight; it is concluded first\n' "$UNLOAD_AGENT" >&2
  await_unload
  printf '  %s: ended by %s; admin answered %s\n' "$UNLOAD_AGENT" "$UNLOAD_HOW" \
    "$(printf '%s\n' "$UNLOAD_SAID" | sed -n '$p')" >&2
}

# **answered_state ANSWER STATE: admin's answer is the state named**, read as
# JSON and never matched as text: 0 where ANSWER is `{"kind":"state",
# "state":STATE}`, non-zero for a refusal, an empty answer or one that does
# not parse. The unload's reader (S22) and the verify load's (#99 area 2
# review, N5) are this one.
answered_state() {
  python3 -c 'import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
sys.exit(0 if isinstance(d, dict) and d.get("kind") == "state" and d.get("state") == sys.argv[2] else 1)' "$1" "$2"
}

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
[ -d "$STACK" ] || die "no stack record at $STACK: bootstrap-stack.sh writes it"
# **The stack record is judged before any value of it is trusted**: the record
# and every entry in it held closed by admin's rule, since a root step below
# acts on the paths it names (the walk of 2026-10-01, #45 round 11).
bad=$(held_closed "$STACK") || die "the stack record $STACK is not held closed by root at $bad"
for entry in "$STACK"/*; do
  bad=$(held_closed "$entry") || die "the stack record's $entry is not held closed by root at $bad"
done

# **One reader for every value this script takes from a declaration**, through
# python3's tomllib, which reads TOML 1.0 before Python 3.15 and 1.1 from it.
# Declarations are written in the 1.0 grammar, per weaver-types-Spec section 2,
# and there the script decodes what admin decodes: a literal string, an escape,
# a dotted key and an inline table each read as the value they are, where a
# line-matching reader saw one spelling and missed or mangled the rest. It
# prints the string at a dotted path, checks that a table stands there, or
# (`any`) that anything does, and answers 3 where the path is absent. A file
# that does not parse, or a value of another kind than asked, refuses by name.
# **`declared KEY KIND [NAME]` reads the document on stdin**, never a path of
# its own: who may open a declaration is the caller's question (below), and
# this reader answers only what the text says. NAME is what a refusal calls
# the document.
declared() {
  python3 -c '
import sys, tomllib
key, want = sys.argv[1], sys.argv[2]
path = sys.argv[3] if len(sys.argv) > 3 else "the declaration"
try:
    value = tomllib.load(sys.stdin.buffer)
except (OSError, tomllib.TOMLDecodeError) as e:
    sys.exit(f"{path} is not a TOML document this python3 reads; a declaration is written in TOML 1.0, which every reader in the suite reads (weaver-types-Spec section 2): {e}")
for part in key.split("."):
    if not isinstance(value, dict) or part not in value:
        sys.exit(3)
    value = value[part]
if want == "string" and isinstance(value, str):
    print(value)
elif not (want == "any" or (want == "table" and isinstance(value, dict))):
    sys.exit(f"{path}: {key} is not a {want}")
' "$@"
}

# **Every read of a declaration under a territory is the operator's own**,
# through the state group that passes the territory and the access group that
# reads in it, which create-agent.sh joins the operator to.
# `declared_in DECL KEY KIND`: the declaration read whole first, so a read that
# fails is a failure and never an empty document that reads as absence.
declared_in() {
  local text
  text=$(cat -- "$1") || return 1
  printf '%s\n' "$text" | declared "$2" "$3" "$1"
}

# **carries_access_entries PATH: admin's access-control look** (#99 area 2
# review, N1), as weaver-admin's `carries_access_entries` judges the territory
# and `save-points/`: either POSIX ACL attribute standing on PATH, read
# without following a link, is an entry, and admin refuses any. Answers 0
# where one stands, 1 where none does, and 2 where the look cannot answer,
# which every caller refuses rather than reading as none.
carries_access_entries() {
  python3 -c '
import errno, os, sys
for name in ("system.posix_acl_access", "system.posix_acl_default"):
    try:
        os.getxattr(sys.argv[1], name, follow_symlinks=False)
    except OSError as e:
        if e.errno in (errno.ENODATA, errno.EOPNOTSUPP):
            continue
        sys.exit(2)
    sys.exit(0)
sys.exit(1)
' "$1"
}

# **Every box fact is required, because this script's whole purpose is that
# two boxes end up the same.** `read_key` answers empty for a key that is not
# there, so a fact read and not checked is a divergence the run carries
# silently, and the seats only find it by comparing results later.
WORKER_BINARY=$(read_key worker-binary)
[ -n "$WORKER_BINARY" ] || die "no worker-binary in the stack record $STACK"
# **A carried box is not updated here** (weaver-admin-PRD section 7.2): its
# install tuple names the carry set it installed (deploy/install-carry.sh),
# and this script builds the checkout it runs from and installs that build,
# which no carry set names. A carried box takes a newer set by the new set's
# own deploy/decommission.sh, which archives and removes every agent on the box
# and the stack, and then install-carry.sh (deploy/REDEPLOY.md section 3a).
CARRIED=""
if [ -e "$STACK/install-tuple" ] || [ -L "$STACK/install-tuple" ]; then
  CARRIED=$(sed -n 's/^carry = //p' -- "$STACK/install-tuple") \
    || die "cannot read $STACK/install-tuple to tell whether a carry set installed this box"
fi
if [ -n "$CARRIED" ]; then
  die "this box's stack was installed from the carry set $CARRIED, and update-stack.sh would replace it with a build that names no carry set. To put a newer set on it, take the box down with the new set's own deploy/decommission.sh, which archives and removes every agent on the box and the stack, and then run install-carry.sh (deploy/REDEPLOY.md section 3a). Run the new set's copy, not the one under the prefix: the purge removes <prefix>/deploy, so a rerun after a removal that failed would find no script there."
fi
BIN_DIR=$(dirname "$WORKER_BINARY")
refuse_python_binary "$WORKER_BINARY" "the stack's worker-binary"
refuse_python_binary "$(read_key spu-binary)" "the stack's spu-binary"
PREFIX=$(read_key prefix)
[[ "$PREFIX" == /* ]] || die "no absolute prefix in the stack record $STACK"
refuse_python_install "$PREFIX" "$BIN_DIR"
# **The service's unit names the bin folder unquoted** (deploy/admin-service.sh),
# so a bin folder holding a space, a backslash or a percent sign would lay an
# ExecStart= systemd splits or expands. Refused before anything is planned.
admin_bin_dir_plain "$BIN_DIR" \
  || die "the stack's bin folder $BIN_DIR holds a character outside [A-Za-z0-9/._-], which the weaver-admin service's unit cannot name in ExecStart= unquoted"
# **The engine's libraries go where the record's `library-path` names**, the
# directory bootstrap-stack.sh made and copied into each agent's root, which
# admin judges and sets as the worker's LD_LIBRARY_PATH (weaver-admin-Spec
# section 6). This run installs into it and never rewrites the key: the
# directory stays where it was, and only its files move. It is held closed by
# admin's rule before any root step acts in it.
LIB_DIR=$(read_key library-path)
[[ "$LIB_DIR" == /* ]] || die "no absolute library-path in the stack record $STACK"
[ -d "$LIB_DIR" ] || die "the stack record's library-path $LIB_DIR does not stand as a directory: bootstrap-stack.sh makes it"
bad=$(held_closed "$LIB_DIR") || die "the stack record's library-path $LIB_DIR is not held closed by root at $bad, which admin refuses at every load"

# **A box still on the box-wide layout refuses before anything is built.**
# Before 2026-10-01 admin read one configuration for every agent, its
# allow-list naming them and its `agent-config-directory` holding their
# declarations. The admin this script installs reads only `<base>/<agent>/`,
# so on such a box it would find no agent at all, and every one would refuse
# after the install. Such a box is not migrated: it is taken down and stood
# up again by REDEPLOY.md sections 1 to 4, and its agents recreated.
for retired in allow-list agent-config-directory spu-implementations agent-spu; do
  [ ! -e "$ADMIN_BASE/$retired" ] || die "$ADMIN_BASE/$retired stands: this box is on the box-wide layout of before 2026-10-01, \
which this script does not carry forward. Take the box down and stand it up again by deploy/REDEPLOY.md sections 1 to 4, \
recreating its agents with deploy/create-agent.sh."
done
# **An agent still running under a unit of the layout before #50 refuses.**
# The admin this script installs starts no unit and stops none: it ends a run
# by its run lock, which a unit's worker never took. So a worker a unit still
# serves would outlive the install, unreachable by the new `unload`. Unload
# each such agent with the admin that started it, take it down by
# HowToDeployANewAgent.md section 7 and recreate it with create-agent.sh.
# A box without systemd has no such unit: no `systemctl`, or none running as
# the system manager, which `/run/systemd/system` marks (sd_booted(3)), since
# a client installed beside another init cannot reach a manager (Codex on
# #79). One whose systemd cannot answer refuses, a failed look never read as
# no unit.
# **Every state in which a unit can hold a worker refuses**: active, and the
# transitions into and out of it, `activating`, `reloading` and
# `deactivating`, which systemctl lists apart from `active` (Codex on #79).
# The look runs here, before anything is built, and again just before the
# first binary is replaced, since the test and the build take minutes.
refuse_legacy_units() {
  local listing units
  command -v systemctl >/dev/null && [ -d /run/systemd/system ] || return 0
  listing=$(systemctl list-units 'weaver-worker@*' --state=active,activating,reloading,deactivating \
      --no-legend --plain 2>&1) \
    || die "cannot ask systemd whether units of the layout before #50 still serve: $listing"
  units=$(printf '%s\n' "$listing" | awk 'NF {print $1}' | tr '\n' ' ')
  [ -z "${units// /}" ] || die "units of the layout before #50 still serve: $units. Unload each such agent with the admin that started it, take it down by deploy/HowToDeployANewAgent.md section 7 and recreate it with deploy/create-agent.sh, then rerun."
}
refuse_legacy_units

# **The remedy every refusal of an older form names**, on the operator's
# ruling of 2026-10-08 on #1: an agent of an older form is a throwaway,
# recreated rather than migrated.
recreate() { # recreate AGENT
  printf 'Recreate %s with deploy/create-agent.sh after its take-down by deploy/HowToDeployANewAgent.md section 7, then rerun.' "$1"
}

# **The agents are the roots under the base**, named as admin's name check
# admits them (ASCII letters, digits, `-` and `_`), so a staged root
# `create-agent.sh` left under a dot-name is not one. A symlink is not a root.
# Every other root is an agent naming its `territory`, where its declaration
# is `agent.toml`. **A root of an older form refuses by name**: one holding
# `agent.toml` itself, or the retired `run-tool`, `control-tool`,
# `unit-properties` or `log-path` (the layout before #50); one naming a
# `declaration-directory` (the layout before 2026-10-07); and one naming
# neither key, which admin refuses at every verb.
# **A root this user cannot read refuses, naming it, and is never left out.**
# Every step below reads each root as this user, without privilege: the key
# comparison, the store reconciliation, the plan. A root closed to this user
# answered `-f agent.toml` false and dropped out of AGENTS, so `--install`
# replaced the shared binaries, verified only the agents it could see and
# called the box current (Codex on #45). `create-agent.sh` makes every root
# 0755, so a closed one is a hand-made state, and the run stops on it.
OPERATOR_NAME=$(id -un)
[ -r "$ADMIN_BASE" ] && [ -x "$ADMIN_BASE" ] \
  || die "$ADMIN_BASE cannot be listed by $OPERATOR_NAME, so its agent roots cannot be enumerated"
AGENTS=""
# **The root keys of layouts admin no longer reads**, beside
# `declaration-directory` below: admin's `RETIRED_ROOT_KEYS` (weaver-admin
# main.rs) holds the same names, and test_plans holds the two lists equal.
RETIRED_ROOT_KEYS="agent.toml run-tool control-tool unit-properties log-path log-directory"
for root in "$ADMIN_BASE"/*/; do
  root=${root%/}
  [ -d "$root" ] && [ ! -L "$root" ] || continue
  agent=${root##*/}
  [[ "$agent" =~ ^[A-Za-z0-9_-]+$ ]] || continue
  [ -r "$root" ] && [ -x "$root" ] \
    || die "$root is closed to $OPERATOR_NAME, so whether it is an agent, and what it names, cannot be read. Open it to 0755 as create-agent.sh makes it, then rerun."
  # Looked at as admin looks, of the name and never its target, so a link
  # at a retired name refuses as admin's refuses it (Codex on #105).
  for retired in $RETIRED_ROOT_KEYS; do
    if [ -e "$root/$retired" ] || [ -L "$root/$retired" ]; then
      die "$agent: its root $root holds $retired, the layout before #50, which the admin this installs does not read. $(recreate "$agent")"
    fi
  done
  if [ -e "$root/declaration-directory" ] || [ -L "$root/declaration-directory" ]; then
    die "$agent: its root $root names a declaration-directory, the layout before 2026-10-07, which the admin this installs does not read. $(recreate "$agent")"
  fi
  [ -f "$root/territory" ] && [ ! -L "$root/territory" ] \
    || die "$agent: its root $root names no territory as a regular file, which admin refuses at every verb. $(recreate "$agent")"
  # **An agent whose runner's account stands refuses** (the operator's ruling
  # of 2026-10-08 on #1): the runner is shell-con now, and no script of this
  # build takes that account down. An agent named `<agent>-runner` owns an
  # account of the same name, so where its root stands, the account is its own.
  if [ ! -e "$ADMIN_BASE/$agent-runner" ] && [ ! -L "$ADMIN_BASE/$agent-runner" ]; then
    rc=0
    getent passwd "weaver-$agent-runner" >/dev/null || rc=$?
    case $rc in
      0) die "$agent: the account weaver-$agent-runner stands, of the layout before the runner became shell-con. The scripts of this build do not take it down. Take $agent down by section 7 of deploy/HowToDeployANewAgent.md as it stands at the commit the agent was made from, with that commit's scripts, recreate it with deploy/create-agent.sh, then rerun." ;;
      2) ;;
      *) die "$agent: whether the account weaver-$agent-runner stands cannot be read: getent exited $rc" ;;
    esac
  fi
  # Space-separated with no leading space, so the box facts print the list
  # in their column; every other use splits it or tests it for empty.
  AGENTS="${AGENTS:+$AGENTS }$agent"
done
# **A stack with no agent is updated all the same** (#39): the refresh, the
# test, the build and the install need no agent, and the steps that act on
# agents (the window's hold and unload, the reconcile and the verify) each say
# there is none and pass.

# **One key of an agent's root, trimmed, an absolute path**, or a refusal by
# name; empty where the key does not stand.
root_path() { # root_path AGENT KEY
  local value
  [ -e "$ADMIN_BASE/$1/$2" ] || return 0
  value=$(cat "$ADMIN_BASE/$1/$2" 2>/dev/null) \
    || die "$ADMIN_BASE/$1/$2 stands and cannot be read by $OPERATOR_NAME, so whether this run updates $1 is unknown"
  value=${value#"${value%%[![:space:]]*}"}; value=${value%"${value##*[![:space:]]}"}
  [[ "$value" == /* ]] || die "$1: its root's $2 is not an absolute path"
  printf '%s' "$value"
}
territory_of() { # territory_of AGENT: prints its territory
  local t
  t=$(root_path "$1" territory) || exit 1
  [ -n "$t" ] || die "$1: its root's territory is empty"
  printf '%s' "$t"
}
# Each root can name binaries outside the stack's paths. Refuse the known
# retired names there too, before a build or any replacement of shared files.
for agent in $AGENTS; do
  for key in worker-binary spu-binary; do
    own=$(root_path "$agent" "$key") || exit 1
    refuse_python_binary "$own" "$agent: its $key"
  done
done
# **Each agent's declaration, read as the operator.** It is `agent.toml` in the
# territory, root:weaver-<agent>-admin 0640, which the operator reads through the access
# group, past the territory the state group passes. One it cannot read
# refuses by name and is never left out, on the ground the root's check gives.
declaration_of() { # declaration_of AGENT: prints the path of its agent.toml
  local dir
  dir=$(territory_of "$1") || exit 1
  printf '%s/agent.toml' "$dir"
}
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  [ -r "$decl" ] || die "$agent: its declaration $decl cannot be read by $OPERATOR_NAME. It stands in the territory, which the state group weaver-$agent-state passes and the access group weaver-$agent-admin reads: join both (create-agent.sh adds the operator to them), and take a new login before they apply."
done

# **A declaration carrying an identity refuses by name** (weaver-types-Spec
# section 2, on the operator's ruling of 2026-10-06 that the system prompt is
# state): the inline identity of before that date, and the `identity-file`
# key of #57, are each a key the admin this installs refuses as an unknown
# field at every verb.
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  for key in identity identity-file; do
    rc=0
    declared_in "$decl" "spu-instruction.decoder.$key" any >/dev/null || rc=$?
    case $rc in
      0) case $key in
           identity) form="the inline identity of before 2026-10-06" ;;
           *) form="the identity-file key of #57" ;;
         esac
         die "$agent: its declaration $decl carries spu-instruction.decoder.$key, $form, which the admin this installs refuses as an unknown field. $(recreate "$agent")" ;;
      3) ;;
      *) die "$agent: the declaration's spu-instruction.decoder does not read, see above" ;;
    esac
  done
done

# **A declaration carrying `permission-mode` refuses by name** (#29, the
# operator's rulings of 2026-10-15 and 2026-10-16): the field is retired, the
# elected tool set and the shell's compiled command list being the
# permission, and the admin this installs refuses it as an unknown field at
# every verb. Refused here, before the build, rather than at step 8's
# validate after it.
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  # loop-file retires with the Python worker on 2026-10-20 (#180), and
  # trace-sink with the trace's file, the record streaming to the weaver-admin
  # service (#837).
  for key in permission-mode loop-file trace-sink; do
    issue=29
    [ "$key" != loop-file ] || issue=180
    [ "$key" != trace-sink ] || issue=837
    rc=0
    declared_in "$decl" "$key" any >/dev/null || rc=$?
    case $rc in
      0) remedy=$(recreate "$agent")
         # **trace-sink's remedy takes the agent down before the update**
         # (CodeRabbit on #844), as model-binding's does: the admin standing
         # now requires the key, so a recreation before the update fails at
         # its connector probe, and one by the installed script writes the
         # key again.
         [ "$key" != trace-sink ] \
           || remedy="The admin standing now requires trace-sink, so a recreation before this update fails at its connector probe. Take $agent down by deploy/HowToDeployANewAgent.md section 7, rerun this update with its root absent, then recreate it with deploy/create-agent.sh."
         die "$agent: its declaration $decl carries $key, retired by #$issue, which the admin this installs refuses as an unknown field. $remedy" ;;
      3) ;;
      *) die "$agent: the declaration does not read, see above" ;;
    esac
  done
done

# **A declaration lacking a sampling default is named, before the build**
# (weaver-coordinator-Spec section 6.1): the harness this installs reads six names
# from spu-instruction.decoder's tunable-values at every load and refuses the
# load where any is missing, naming it. A plan names each such agent with the
# keys it lacks and goes on. An --install refuses while any stands, before
# anything is replaced, since every load of that agent after the install
# would refuse. The values that keep the behaviour of the build before the
# sampling carrier are the ones create-agent.sh writes. A declaration whose
# binding-kind is diagnostic is passed: the reader requires none of the six
# there, and an absent binding-kind means serving, as admin reads it.
SAMPLING_NAMES="temperature top-k top-p repetition-penalty repetition-window seed"
SAMPLING_TODAY="temperature = 0.7, top-k = 40, top-p = 0.95, repetition-penalty = 1.1, repetition-window = 64"
SAMPLING_SHORT=()
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  rc=0
  kind=$(declared_in "$decl" binding-kind string) || rc=$?
  case $rc in
    0) [ "$kind" != diagnostic ] || continue ;;
    3) ;;
    *) die "$agent: the declaration's binding-kind does not read, see above" ;;
  esac
  lacking=""
  for name in $SAMPLING_NAMES; do
    rc=0
    declared_in "$decl" "spu-instruction.decoder.tunable-values.$name" any >/dev/null || rc=$?
    case $rc in
      0) ;;
      3) lacking="${lacking:+$lacking, }$name" ;;
      *) die "$agent: the declaration's spu-instruction.decoder.tunable-values does not read, see above" ;;
    esac
  done
  [ -z "$lacking" ] || SAMPLING_SHORT+=("$agent: its declaration $decl lacks tunable-values $lacking")
done
if [ ${#SAMPLING_SHORT[@]} -gt 0 ]; then
  say "agents whose declaration lacks a sampling default"
  printf '  %s\n' "${SAMPLING_SHORT[@]}"
  printf '  every load of these after the install refuses, naming the first missing key.\n'
  printf '  add each key to spu-instruction.decoder tunable-values with sudoedit. The values\n'
  printf '  that keep the behaviour of the build before this one: %s.\n' "$SAMPLING_TODAY"
  printf '  seed was already required and keeps the value the agent declared.\n'
  printf '  the build standing now reads none of the five, so they can be added before the install.\n'
  [ "$INSTALL" -eq 0 ] \
    || die "an --install refuses while an agent's declaration lacks a sampling default, named above. Add the keys, then rerun."
fi

# **A serving declaration whose base binding lacks its digest or precision
# refuses by name** (weaver-types-Spec section 2): the admin this installs
# requires `sha256` and `file-type` on the serving decode binding at every
# verb, and the build standing now refuses both as unknown fields, so neither
# can be added before the install. Such an agent was made under an earlier
# declaration, and is recreated (the operator's ruling of 2026-10-08 on #1),
# its base declared with create-agent.sh's `--sha256` and `--file-type`. A
# diagnostic declaration is passed, the two being optional there, and a
# declaration with no binding refuses at the parse for that.
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  rc=0
  kind=$(declared_in "$decl" binding-kind string) || rc=$?
  case $rc in
    0) [ "$kind" != diagnostic ] || continue ;;
    3) ;;
    *) die "$agent: the declaration's binding-kind does not read, see above" ;;
  esac
  rc=0
  declared_in "$decl" "spu-instruction.decoder.model-binding.artifact" any >/dev/null || rc=$?
  case $rc in
    0) ;;
    3) continue ;;
    *) die "$agent: the declaration's spu-instruction.decoder.model-binding does not read, see above" ;;
  esac
  for key in sha256 file-type; do
    rc=0
    declared_in "$decl" "spu-instruction.decoder.model-binding.$key" any >/dev/null || rc=$?
    case $rc in
      0) ;;
      3) die "$agent: its declaration $decl lacks spu-instruction.decoder.model-binding.$key, which the admin this installs requires of a serving binding, and the build standing now refuses it as an unknown field, so a recreation before this update fails at its connector probe. Take $agent down by deploy/HowToDeployANewAgent.md section 7, rerun this update with its root absent, then recreate it with deploy/create-agent.sh." ;;
      *) die "$agent: the declaration's spu-instruction.decoder.model-binding does not read, see above" ;;
    esac
  done
done

# **Every agent's territory is judged as the admin this installs judges it,
# before anything is built** (#99 area 2 review, N1): admin
# refuses at every verb a territory that is not root's, grouped to the state
# group, at exactly 0710 (a setgid bit refuses), with no access entry, under
# directories root holds closed, holding a `save-points/` root's at the access
# group, exactly 0750, with no access entry. Each refuses by name. A
# territory off that law is not laid to it here: it is an older form, and its
# agent is recreated (the Planner's ruling of 2026-10-08 on #1). Asked as the
# operator, who passes the territory by the state group.
for agent in $AGENTS; do
  territory=$(territory_of "$agent") || exit 1
  [ -d "$territory" ] && [ ! -L "$territory" ] \
    || die "$agent: its territory $territory does not stand as a directory, or is a link, which admin refuses at every verb. $(recreate "$agent")"
  canonical=$(realpath -e -- "$territory") || die "$agent: its territory $territory does not resolve"
  # **Named by its canonical path**, as admin's `judge_territory` requires
  # (#99 area 2, H3): a key reaching it through a link refuses at every verb.
  [ "$canonical" = "$territory" ] \
    || die "$agent: its root names its territory as $territory, which resolves to $canonical, and admin requires the canonical path. $(recreate "$agent")"
  bad=$(held_closed "$(dirname -- "$canonical")") \
    || die "$agent: $bad, above its territory, is not held closed by root, which admin refuses at every verb"
  IFS=: read -r t_owner t_group t_mode < <(stat -c '%u:%G:%a' -- "$territory" 2>/dev/null) \
    || die "$agent: cannot read the owner, group and mode of its territory $territory as $OPERATOR_NAME"
  [ "$t_owner" = 0 ] \
    || die "$agent: its territory $territory is uid $t_owner's, and admin requires root's. $(recreate "$agent")"
  off=()
  [ "$t_group" = "weaver-$agent-state" ] || off+=("grouped $t_group")
  (( 8#$t_mode & 8#2000 )) && off+=("setgid")
  [ "$(( 8#$t_mode & ~8#2000 ))" = "$(( 8#710 ))" ] || off+=("mode $t_mode")
  rc=0; carries_access_entries "$territory" || rc=$?
  case $rc in
    0) off+=("carrying access entries") ;;
    1) ;;
    *) die "$agent: whether its territory $territory carries access entries cannot be read" ;;
  esac
  sp=$territory/save-points
  if [ -L "$sp" ]; then
    die "$agent: $sp is a link, which admin refuses; remove it, then rerun"
  elif [ -e "$sp" ]; then
    [ -d "$sp" ] || die "$agent: $sp is not a directory, which admin refuses; remove it, then rerun"
    IFS=: read -r s_owner s_group s_mode < <(stat -c '%u:%G:%a' -- "$sp" 2>/dev/null) \
      || die "$agent: cannot read the owner, group and mode of $sp as $OPERATOR_NAME"
    [ "$s_owner" = 0 ] || die "$agent: $sp is uid $s_owner's, and admin requires root's; remove it, then rerun"
    [ "$s_group" = "weaver-$agent-admin" ] || off+=("save-points/ grouped $s_group")
    (( 8#$s_mode & 8#2000 )) && off+=("save-points/ setgid")
    [ "$(( 8#$s_mode & ~8#2000 ))" = "$(( 8#750 ))" ] || off+=("save-points/ mode $s_mode")
    rc=0; carries_access_entries "$sp" || rc=$?
    case $rc in
      0) off+=("save-points/ carrying access entries") ;;
      1) ;;
      *) die "$agent: whether $sp carries access entries cannot be read" ;;
    esac
  elif [ -x "$territory" ]; then
    off+=("no save-points/")
  else
    die "$agent: whether $sp stands cannot be seen by $OPERATOR_NAME, who passes the territory by the state group weaver-$agent-state: join it (create-agent.sh adds the operator to it), and take a new login before it applies."
  fi
  if [ ${#off[@]} -gt 0 ]; then
    why=$(printf '%s, ' "${off[@]}")
    die "$agent: its territory $territory stands ${why%, }, which admin refuses at every verb: it requires root:weaver-$agent-state 0710 with no setgid bit and no access entry, holding save-points/ root:weaver-$agent-admin 0750 with none. $(recreate "$agent")"
  fi
done

# **Where cargo builds is asked rather than assumed.** This box sets
# `CARGO_TARGET_DIR`, so `target/release` does not exist here, and every
# comparison against it silently found no file, skipped every binary, and
# reported the box current while three-week-old binaries stood installed.
# A path that can be wrong without saying so is worse than no comparison.
# **The answer is judged on whether cargo answered, not on whether the
# directory is there yet.** A clean rebuild has no release directory at this
# point, so testing for one sent a box that sets `CARGO_TARGET_DIR` back to
# `target/release` and reopened the defect above through a second door. Where
# cargo names no target directory at all there is nothing to fall back to
# that would not be a guess, so the run refuses instead.
# **The answer is read out of the JSON rather than matched out of it.** A
# regular expression does not decode what JSON escapes, so a target directory
# holding a backslash kept it doubled and one holding a quote truncated at
# the quote, both giving a non-empty path that is wrong. Measured: a real
# `/tmp/a"b` came back as `/tmp/a\`. This script already parses JSON with
# python for the same reason, so the reader is the one it has.
# **The refusal below has to be reachable.** Under `pipefail` a failing cargo
# takes the whole assignment down, and with `set -e` the run ended on cargo's
# own exit code with nothing said. Measured at 101 and silent. The failure is
# absorbed here so the empty answer reaches the line written to name it.
BUILT=$( (cargo metadata --format-version 1 --no-deps --offline --locked 2>/dev/null \
  | python3 -c 'import json, sys
try:
    print(json.load(sys.stdin).get("target_directory", ""))
except ValueError:
    pass') || true )
[ -n "$BUILT" ] || die "cargo metadata names no target directory, so where the build lands is unknown"
BUILT="$BUILT/release"

# **The features the build takes decide what an agent can elect.**
# `weaver-state` carries its engines behind features, so a build that does not
# name an engine installs a member that refuses every agent electing it.
# Measured 2026-09-11: karl's load refused with `descriptors_unusable` while
# the territory's state.log held the real fault, `no engine named "postgres"
# in this binary`, and the installed member carried none of the postgres
# symbols the pinned experiment stacks do.
#
# **Every engine the stack serves is named, the default one included.**
# `weaver-state` is `default = ["sqlite"]`, so an earlier form of this line
# shipped sqlite by inheritance while claiming to enumerate what is in.
# Narrowing that default, or passing `--no-default-features` for any reason,
# would then have refused every sqlite-electing agent: this act's own fault in
# the other engine, with this line printing a set that said nothing about it.
# Substrates arrive one at a time and each is named rather than inherited.
#
# **Two sets, because the test step selects fewer packages than the build.**
# A feature of a package the step does not select refuses with `none of the
# selected packages contains this feature`, so the members' set is stated once
# and the spu's is added for the build alone.
# **What the deployment installs is named, not discovered.** A form of the
# plan below walked the build directory to find its subject, and this box sets
# `CARGO_TARGET_DIR` to a directory another project shares: the plan proposed
# installing fifty-odd files, every `.d` and `.rlib` among them, and `hades`
# and its libraries from a workspace that has nothing to do with this one.
# Discovering the subject from a directory is how a deployment installs what
# it was never asked to. The build also makes `weaver-spu-classify`, which
# this script does not ship; `weaver-analysis` left the workspace for its own
# repository on 2026-09-30. The build below is
# the whole workspace, the frontend having left the repository on 2026-09-26.
# A member joins the installed set by being written here.
MEMBERS="worker weaver-admin weaver-gate weaver-spu weaver-state weaver-loop-launch weaver-admin-service weaver-shell-con"
# **The agent's shell** (#29): the static busybox build-busybox.sh writes
# beside the members, and its applet list, installed into the members'
# directory and rolled back with them.
SHELL_FILES="busybox busybox.applets"
# **The loop runner's folder and its grant** (weaver-coordinator-Spec section 2.5,
# deploy/loop-grant.sh), under the stack record's prefix: the runner and the
# board from loop-runner/, and the grant computed again at every run, as the
# operator, from the interpreter that stands, laid and rolled back with the
# binaries.
LOOP_PYTHON=${WEAVER_LOOP_PYTHON:-/usr/bin/python3}
loop_paths "$PREFIX"

MEMBER_FEATURES=weaver-state/sqlite
SPU_FEATURES=weaver-spu/cuda
FEATURES="$SPU_FEATURES,$MEMBER_FEATURES"
# The engine's shared objects, the crate that builds them, the loader's
# entry and the CUDA directory it names are deploy/engine-libraries.sh's,
# which bootstrap-stack.sh sources as well. The entry is written here only
# where bootstrap's is missing.

# ---------------------------------------------------------------- 1. box facts
say "box"
# **The shell's build needs its tools before the long build, not after** (#29).
"$REPO/deploy/build-busybox.sh" --preflight || exit 1
printf '  host          %s\n' "$(uname -n)"
printf '  stack record  %s\n' "$STACK"
printf '  admin base    %s\n' "$ADMIN_BASE"
printf '  agents        %s\n' "${AGENTS:-(none: nothing to unload, reconcile or verify)}"
printf '  bin dir       %s\n' "$BIN_DIR"
printf '  library dir   %s\n' "$LIB_DIR"
printf '  worker-binary %s\n' "$WORKER_BINARY"
# **Each agent's binary paths are its own and this run does not move them.**
# It installs over the files at the stack record's paths, so an agent whose
# root names those paths is updated in place and nothing in its root changes;
# one whose root names another file (an SPU chosen with `create-agent.sh
# --spu`, or a path written by hand) keeps serving that file, and is printed
# here so the reader knows this run does not reach it. Its `library-path` is
# read the same way: the libraries go into the record's directory alone. Its
# `gate-con-binary` is held against the path this run writes into the record.
for agent in $AGENTS; do
  for key in worker-binary gate-binary spu-binary library-path gate-con-binary; do
    # A key that stands and does not read is not an absent one (Codex on #45).
    if [ -e "$ADMIN_BASE/$agent/$key" ] && [ ! -r "$ADMIN_BASE/$agent/$key" ]; then
      die "$ADMIN_BASE/$agent/$key stands and cannot be read by $(id -un), so whether this run updates $agent is unknown"
    fi
    own=$(cat "$ADMIN_BASE/$agent/$key" 2>/dev/null || true)
    case $key in gate-con-binary) want=$CONNECTOR_BIN/gate-con ;; *) want=$(read_key "$key") ;; esac
    [ "$own" = "$want" ] \
      || printf '  %-12s %s = %s, not the stack record'"'"'s; this run does not update it\n' "$agent" "$key" "${own:-(absent)}"
  done
done
# **The built-from path is a box fact and is printed as one.** It differs
# between the seats, one of them setting `CARGO_TARGET_DIR`, and it was the
# difference that let this script report a box current while comparing
# nothing. A fact that decides the answer belongs where a reader of the
# output can see it.
printf '  built from    %s\n' "$BUILT"
# **The feature set is a box fact for the same reason the paths are**, and it
# is printed as what it is. This line runs before the build and before any
# install, so it is what this run would build with and never a reading of the
# member already on the box. The outcome is read at step 9: a member built
# without an agent's elected engine refuses that agent's load, which the
# verify reads as a load that did not stand.
printf '  will build    %s\n' "$FEATURES"
# **The line names all three things the plan lists and the install moves**:
# the members, the shell's two files and the engine libraries, as
# deploy/REDEPLOY.md says. It named the members and the libraries alone.
printf '  will install  %s, the shell (%s), the loop runner (%s grant, in %s, and its pycache folder), the weaver-admin service'"'"'s units (%s, in %s), the connectors (%s, in %s, and their units), and the engine libraries (%s) built by %s\n' \
  "$MEMBERS" "$SHELL_FILES" "$LOOP_FILES" "$LOOP_DIR" "$ADMIN_UNITS" "$ADMIN_UNIT_DIR" "$CONNECTOR_PROGRAMS" "$CONNECTOR_BIN" "$LIB_GLOBS" "$ENGINE_CRATE"
# **One line, because the query answers once per device.** Three cards gave
# three lines into one `%s`, so two of them printed with no label and no
# indent. The driver is the box's, not the card's, so the first answer is the
# answer; a disagreement between cards is not a thing this plan line reports,
# and verify-load.sh's live driver row faults it at each load.
# **The whole answer is read, then the first line that is a version kept**
# (#39): under `pipefail`, a `head` that closed the pipe on a box with more
# than one card failed it, and an `|| echo none` inside the substitution
# printed a stray `none`. On a box with no card nvidia-smi prints a failure
# sentence, which is no driver, and a card in error prints its own line
# beside the healthy cards' answers.
DRIVER=$(nvidia-smi --query-gpu=driver_version --format=csv,noheader 2>/dev/null || true); DRIVER=$(grep -E '^[0-9]+(\.[0-9]+)+$' <<<"$DRIVER" || true); DRIVER=${DRIVER%%$'\n'*}
printf '  driver        %s\n' "${DRIVER:-none}"

# **The cccl window of #397, read from the header nvcc reads, by no package
# manager** (deploy/install-tuple.sh, `cccl_read`, `cccl_in_window`). Outside
# it the engine does not compile, and a failure here is cheaper than one
# twenty minutes into a build. A version that cannot be read refuses: on a
# box without pacman the check once passed unread.
SELINUX_REFUSAL=$(selinux_build_refusal)
[ -n "$SELINUX_REFUSAL" ] || SELINUX_REFUSAL=$(selinux_tools_refusal)
[ -z "$SELINUX_REFUSAL" ] || die "$SELINUX_REFUSAL"
cccl_read || die "the CCCL version nvcc reads cannot be read: $CCCL_WHY. The build's CCCL window is unchecked, so nothing is built"
printf '  cccl          %s (%s)\n' "$CCCL_READ" "$CCCL_HEADER"
cccl_in_window "$CCCL_READ" || die "cccl $CCCL_READ is outside the 3.1.4-3.3.4 window #397 measured. Fix the pin first."
# **The host compiler is an executable file before the long build**
# (deploy/engine-libraries.sh, `host_compiler`).
host_compiler
printf '  ccbin         %s\n' "$NVCC_CCBIN"
# Where the loader's entry would be written, an unset CUDA_LIB_DIR is derived
# here, before the build, so a toolkit that names none refuses now.
if [ ! -e "$LDSO_CONF" ] && [ ! -L "$LDSO_CONF" ]; then
  cuda_lib_dir
fi

# **What the agents elect is checked against what the build will carry**, on
# the review of 2026-09-13 and for the reason the cccl gate above gives: a
# failure here is cheaper than one twenty minutes into a build, and this class
# cost a build, an install and a rollback before it named itself. `weaver-admin
# validate` cannot cover it. It asked that the binary existed, never that the
# binary carried the engine, which is why karl validated and then refused at
# load.
#
# **The two statements are separate on purpose and reconciled here.**
# `create-agent.sh` writes the engine into a declaration and this script names
# what the build carries, and neither reads the other. That is tolerable only
# while something compares them, so this is that something: edit one and not
# the other and the run refuses by name before it spends the build.
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  [ -f "$decl" ] || continue
  # The engine at `state-store.engine`, read by `declared` as the string
  # admin decodes, and an absent election means the crate's own default,
  # sqlite.
  rc=0
  elected=$(declared_in "$decl" state-store.engine string) || rc=$?
  case $rc in
    0) ;;
    3) elected=sqlite ;;
    *) die "$agent: the declaration's store election does not read, see above" ;;
  esac
  # Every agent stands on its member (weaver-types-Spec section 2): `none`
  # is no engine, admin refuses it at the parse, and no `weaver-state/none`
  # feature exists, so it is refused here with the rest.
  case ",$FEATURES," in
    *",weaver-state/$elected,"*) ;;
    *) die "$agent elects the $elected store, which is not an engine this build provides (it carries $FEATURES), so the member would refuse it at load. $(recreate "$agent")" ;;
  esac
done
printf '  elected store every agent under the base elects one this build carries\n'

printf '  territories   every territory a root names stands as admin judges it\n'

# --------------------------------------------------------------- 2. update main
say "tree"
# **A failed refresh is not a stale-but-fine refresh.** Suppressing it would
# fast-forward to whatever origin/main last said and then report that commit
# as the box's, which is the kind of quiet staleness this script exists to
# remove rather than introduce.
git remote update origin >/dev/null || die "cannot refresh origin; refusing to build against a stale origin/main"
BEFORE=$(git rev-parse --short HEAD)
BRANCH=$(git branch --show-current)
# **A detached checkout is named by its commit**: `--show-current` answers
# an empty line there, and a pinned install runs from a detached worktree,
# so the line read "on branch , not fast-forwarding" on every pinned run.
if [ "$BRANCH" = "main" ]; then
  git merge --ff-only origin/main >/dev/null 2>&1 || die "main will not fast-forward; resolve by hand"
elif [ -z "$BRANCH" ]; then
  printf '  detached at %s, not fast-forwarding\n' "$BEFORE"
else
  printf '  on branch %s, not fast-forwarding\n' "$BRANCH"
fi
AFTER=$(git rev-parse --short HEAD)
# The install tuple names this commit in full, read here and not after the
# build, since the checkout may move during it.
COMMIT=$(git rev-parse HEAD)
printf '  %s -> %s\n' "$BEFORE" "$AFTER"
# **The run checks with the code it installs** (#81): the checks above ran from
# the copy that started, so a fast-forward that moved HEAD ends the run, and the
# next one starts from the fetched copy.
[ "$BEFORE" = "$AFTER" ] || die "the pull moved the tree, and this run's checks are those of $BEFORE. Nothing was built or installed. Run it again."
# **A commit names what is installed only if the tree matches it.** Any
# uncommitted edit, a hand-changed source or a lock cargo repaired on its way
# past, installs under this commit's name and the closing line says the box
# is current at something it is not.
# **An untracked file is an uncommitted edit too.** `git diff-index` compares
# the commit against what git already tracks and never sees a new file, so a
# source dropped in beside the others passed this gate. The porcelain status
# reports it, leaves ignored files alone, and refreshes the index on its way
# past, which also retires the stat-dirty false refusal the old form could
# give after a checkout.
# **A gate that cannot read the tree refuses rather than passing.** Inside a
# test the substitution's own failure is not the test's status, so a git that
# answered nothing at all, a corrupt index among the reasons, read as an
# empty status and the gate said clean. Measured: a truncated `.git/index`
# exits 128 and the old form passed the run through. The answer is taken
# first, so a git that could not speak is its own refusal.
TREE_STATUS=$(git status --porcelain=v1 --untracked-files=all) \
  || die "git could not say whether the tree is clean, so $AFTER cannot be trusted to name the build"
[ -z "$TREE_STATUS" ] \
  || die "the tree is dirty, so $AFTER would name a build it did not produce; commit or stash first"
# -------------------------------------------------------------------- 3. test
say "test"
# **The test runs before the build, so it cannot overwrite what the build
# produced.** It takes a narrower feature set by necessity, `weaver-spu` not
# being among its selected packages, and a narrower set resolves features
# differently and recompiles the harness. Run after the build it rewrote both
# worker binaries, so what the plan compared and the install copied was not
# what the recorded build command made. Measured: both came back carrying
# this step's timestamp and a digest other than the build's.
# **`weaver-state` is selected here now**, on the review of 2026-09-13. It was
# not, so the shipped store member first compiled at the build below and its
# postgres engine carried no test at all against sqlite's thirteen. Selecting
# the package is also what lets the step name a `weaver-state` feature, the
# refusal that kept it out being about selection rather than about the flag.
# **The selection is bootstrap-stack.sh's and the two move together.**
# `weaver-analysis` left the workspace on 2026-09-30 and cargo refuses a
# package it does not hold, so it is not selected; a replay that needs the
# analysis binary takes it from WeaverAnalysis's own build.
# **Cargo's output goes to a log, never through a pipe** (#128): a crate
# that fails to compile prints no `test result` line, and the old
# `cargo | grep | awk` answered "0 passed, 0 failed", took grep's status under
# `pipefail` rather than cargo's, and discarded every diagnostic. Cargo's own
# status is kept, the counts are read from the log whole, and a failure, a
# failed test or no test at all prints the failures and the lines cargo names
# as the cause on stderr, and refuses naming the log, which is kept; a clean
# run removes it. The log is the operator's, beside cargo's own
# output in the target directory, named by this run's pid so runs sharing a
# target directory never write each other's, and named as the step begins so
# a long step can be followed.
run_tests() {
  local log="${BUILT%/release}/weaver-deploy-tests-$$.log" rc=0 totals passed failed cause
  mkdir -p -- "${BUILT%/release}" || die "cannot make the target directory ${BUILT%/release} for the test step's log"
  printf '  output: %s\n' "$log"
  cargo test --release --locked \
    -p weaver-trace -p weaver-coordinator -p weaver-state \
    --features "$MEMBER_FEATURES" >"$log" 2>&1 || rc=$?
  # **Only a suite's own complete summary line counts** (#507, #611), its
  # five counts present through `filtered out` (libtest adds the duration
  # only when it measured one), and 0 of them filtered out. Many tests re-run
  # their own binary as a child filtered to one test, and the child shares
  # cargo's stdout: its summary reports the rest as filtered out, and how
  # many of those survive whole varies by run, so counting them moved the
  # count between two runs of one commit. This step passes no filter, so
  # every suite cargo runs reports 0 filtered out. Summary lines can also
  # interleave, and a garbled one read field by field once gave a failed
  # count of 0.29, which `%d` refused under errexit, ending the script on a
  # suite cargo passed. The verdict is cargo's status, which a failed test
  # sets, and a run that counted no test at all. The counts are read from
  # the suites' complete summary lines only and printed as text, so no total
  # a garble could make can end the step or decide it.
  totals=$(awk '
    /^test result: (ok|FAILED)\. [0-9]+ passed; [0-9]+ failed; [0-9]+ ignored; [0-9]+ measured; 0 filtered out/ {p+=$4; f+=$6}
    END {print p+0, f+0}' "$log") \
    || die "cannot read the test step's log $log"
  passed=${totals% *}
  failed=${totals#* }
  printf '  %s passed, %s failed\n' "$passed" "$failed"
  if [ "$rc" -ne 0 ] || [ "$passed" = 0 ]; then
    # **The failures and cargo's cause, never the run's end** (the live plan
    # of 2026-11-09): the harness's suites write queue-pressure JSON lines and
    # every passing test's line to cargo's stdout, and the log's last 60
    # carried them, and the failures block a second time, before the
    # refusal. Echoed, in the log's order: each libtest `failures:` block
    # through its `test result:` line (a FAILED summary outside a block too),
    # the block closed by a summary a child's line garbled (#507) as well;
    # then, outside those blocks, the first 12 of cargo's `error` lines with
    # the 6 after each, and of `panicked at` lines with the message after
    # each, which name a crate that did not compile or a test binary that
    # died. Where none of these stands (a run of no tests), the log's last
    # 20 lines, which then carry no test's output. The whole output stays in
    # the kept log.
    cause=$(awk '
      /^failures:$/ {held = 1}
      held || /^test result: FAILED\./ {print; if (/test result: /) held = 0; next}
      /^error(\[|:)/ && shown < 12 {after = 7; shown++}
      /panicked at / && shown < 12 {if (after < 2) after = 2; shown++}
      after > 0 {print; after--}' "$log") || true
    if [ -n "$cause" ]; then
      printf '%s\n' "$cause" >&2
    else
      tail -n 20 -- "$log" >&2
    fi
    die "the tests did not pass (cargo exited $rc, $passed passed, $failed failed); the whole output is kept in $log"
  fi
  rm -f -- "$log"
}
run_tests

# ------------------------------------------------------------------- 4. build
# The frontend left the repository on 2026-09-26 and ships no member here, so
# the build is the whole workspace: the six installed members and the tools
# beside them.
say "build"
# **The engine's output directory is the one cargo names for this build**,
# never the newest by time (deploy/engine-libraries.sh): the build's machine
# messages go to a file mktemp makes, `engine_out` reads the engine package's
# out_dir from them, and the file is removed. Progress and rendered
# diagnostics stay on stderr as before. A failed build exits with cargo's
# status, its diagnostics above.
# **A commit names every byte the build ships but for one source of the engine**
# (#981), by bootstrap-stack.sh's two settings and for its reasons: nvcc's `-objtemp`, ahead of any
# NVCC_APPEND_FLAGS the operator sets, and ggml's cubin-only list. A card off
# that list gets no ggml device code from this build. Neither setting reaches
# an engine build the target directory already holds, so an update into a
# target an earlier build filled ships the engine objects that build made.
BUILD_MESSAGES=$(mktemp "${BUILT%/release}/weaver-deploy-messages-XXXXXX") \
  || die "no file for the build's messages could be made beside $BUILT"
# No exit trap stands yet (the install arms one), so a signal during the
# long build still removes the file.
trap 'rm -f -- "$BUILD_MESSAGES"' EXIT
rc=0
# **The connectors' two packages are left out** (weaver-connectors-Spec section 3):
# built in one command with them, the agent's programs would be compiled with the
# features that the connectors ask of the libraries both use.
NVCC_CCBIN="$NVCC_CCBIN" \
NVCC_APPEND_FLAGS="-objtemp${NVCC_APPEND_FLAGS:+ $NVCC_APPEND_FLAGS}" \
CMAKE_CUDA_ARCHITECTURES="86-real;89-real;120a-real;121a-real" \
  cargo build --release --locked --workspace --exclude weaver-link --exclude weaver-connectors \
    --message-format=json-render-diagnostics \
    --features "$FEATURES" >"$BUILD_MESSAGES" || rc=$?
# **Then the connectors, by a command of their own**, into the same folder.
[ "$rc" -ne 0 ] || cargo build --release --locked -p weaver-connectors || rc=$?
if [ "$rc" -ne 0 ]; then
  rm -f -- "$BUILD_MESSAGES"
  printf '\nREFUSED: the build failed (cargo exited %s); its diagnostics are above\n' "$rc" >&2
  exit "$rc"
fi
SYS_OUT=$(engine_out "$ENGINE_CRATE" "$BUILD_MESSAGES" "$BUILT/build" || true)
rm -f -- "$BUILD_MESSAGES"
trap - EXIT
[ -n "$SYS_OUT" ] || die "the build reported no single output directory under $BUILT/build for $ENGINE_CRATE, the lock's one package of that name, so which engine libraries it built is unknown"
# The engine was configured with its OpenSSL lookup off, not by a build
# before that rule (deploy/engine-libraries.sh).
engine_without_https "$SYS_OUT"
# And with the processor instructions that the suite requires (#634).
engine_with_instructions "$SYS_OUT"
engine_lib_dir "$SYS_OUT"
SYS_OUT=$ENGINE_LIB
# **The agent's shell, built from its pinned source and configuration** (#29,
# weaver-gate-Spec 8.1): a static busybox and its applet list, written beside
# the members, planned and installed with them, and rolled back with them.
# BUSYBOX_TARBALL, where set, names the pinned tarball on a box without the
# network (deploy/REDEPLOY.md section 3).
build_busybox() {
  if [ -n "${BUSYBOX_TARBALL:-}" ]; then
    "$REPO/deploy/build-busybox.sh" "$BUILT" --tarball "$BUSYBOX_TARBALL"
  else
    "$REPO/deploy/build-busybox.sh" "$BUILT"
  fi
}
build_busybox || die "the shell's busybox did not build"
build_selinux_module "$REPO/deploy/selinux" "$BUILT" || die "the SELinux module did not build (make said why above)"
printf '  engine out    %s\n' "$SYS_OUT"
printf '  ok\n'

# --------------------------------------------------------------------- 5. plan
say "plan"
CHANGED=()
for b in $MEMBERS $SHELL_FILES; do
  [ -f "$BUILT/$b" ] \
    || die "the build produced no $b, so the plan cannot speak for it. Check that $b is still a bin target of this workspace."
  n=$(sha256sum < "$BUILT/$b" | cut -d' ' -f1)
  # **A member the box has never held is a change, not an absence.** The
  # earlier form walked `$BIN_DIR`, so a member the build made and the box had
  # never installed was invisible: the loop skipped it, `CHANGED` never held
  # it, and the run rolled back an install that could not have contained it.
  # The member this act ships is exactly the one a box without it could not
  # have been given.
  if [ ! -f "$BIN_DIR/$b" ]; then
    printf '  %-22s NEW      %s\n' "$b" "${n:0:12}"
    CHANGED+=("$b")
    continue
  fi
  d=$(sha256sum < "$BIN_DIR/$b" | cut -d' ' -f1)
  if [ "$d" = "$n" ]; then
    printf '  %-22s unchanged\n' "$b"
  else
    printf '  %-22s CHANGED  %s -> %s\n' "$b" "${d:0:12}" "${n:0:12}"
    CHANGED+=("$b")
  fi
done
# **A member the stack no longer builds is removed** where the box holds it:
# weaver-trace-relay retired with the trace file, the record streaming to the
# weaver-admin service, and a binary left in the bin directory would ship on
# every image sealed from it (the appliance's make/seal stamps every file
# there). It is kept in the backup first and put back by a rollback.
RETIRED_MEMBERS="weaver-trace-relay"
RETIRED=()
for b in $RETIRED_MEMBERS; do
  if [ -e "$BIN_DIR/$b" ] || [ -L "$BIN_DIR/$b" ]; then
    printf '  %-22s RETIRED  removed: no member of this stack\n' "$b"
    RETIRED+=("$b")
  fi
done
# **The engine's libraries are planned as the members are**, each versioned
# file by its digest against the file of its name in the library directory.
# Before this, an update installed none of them, and a build whose engine
# pin moved ran over the previous bootstrap's libraries while the closing
# line named the new commit (measured on 2026-11-09). The links, the SONAME
# and the bare name, carry no content of their own: each is carried with
# `cp -a` where the box holds no link at its name or one to another target,
# counted here and not listed.
LIB_CHANGED=()
LIB_LINKS=()
LIB_NAMES=()
lib_files=0
for g in $LIB_GLOBS; do
  for f in "$SYS_OUT"/$g; do
    name=${f##*/}
    if [ -L "$f" ]; then
      if [ ! -L "$LIB_DIR/$name" ] || [ "$(readlink -- "$LIB_DIR/$name")" != "$(readlink -- "$f")" ]; then
        LIB_LINKS+=("$name")
      fi
      continue
    fi
    # A pattern that matched nothing stands as itself and names no file.
    [ -f "$f" ] || continue
    lib_files=$((lib_files + 1))
    LIB_NAMES+=("$name")
    n=$(sha256sum < "$f" | cut -d' ' -f1)
    if [ -f "$LIB_DIR/$name" ] && [ ! -L "$LIB_DIR/$name" ]; then
      d=$(sha256sum < "$LIB_DIR/$name" | cut -d' ' -f1)
      if [ "$d" = "$n" ]; then
        printf '  %-22s unchanged\n' "$name"
        continue
      fi
      printf '  %-22s CHANGED  %s -> %s\n' "$name" "${d:0:12}" "${n:0:12}"
    elif [ -e "$LIB_DIR/$name" ] || [ -L "$LIB_DIR/$name" ]; then
      printf '  %-22s CHANGED  (not a regular file) -> %s\n' "$name" "${n:0:12}"
    else
      printf '  %-22s NEW      %s\n' "$name" "${n:0:12}"
    fi
    LIB_CHANGED+=("$name")
  done
done
[ "$lib_files" -gt 0 ] || die "no engine library matched $LIB_GLOBS under $SYS_OUT, so the build's engine cannot be installed"
[ ${#LIB_LINKS[@]} -eq 0 ] || printf '  %-22s %s to carry with cp -a\n' "(library links)" "${#LIB_LINKS[@]}"
# **A name the build no longer makes goes.** The versioned names carry the
# engine's build number, so a moved pin leaves the old file beside the new
# one, and `ldconfig` points each SONAME link at the highest version it finds
# in the directory, the old one where the pin moved back. Each name the globs
# match in the library directory that the build's out/lib (or out/lib64) does
# not hold is removed under the same window, kept in the backup's lib/ and put
# back by a rollback.
LIB_STALE=()
stale_links=0
for g in $LIB_GLOBS; do
  for f in "$LIB_DIR"/$g; do
    [ -e "$f" ] || [ -L "$f" ] || continue
    name=${f##*/}
    if [ -e "$SYS_OUT/$name" ] || [ -L "$SYS_OUT/$name" ]; then continue; fi
    LIB_STALE+=("$name")
    if [ -L "$f" ]; then
      stale_links=$((stale_links + 1))
    else
      printf '  %-22s REMOVED  %s\n' "$name" "$(sha256sum < "$f" | cut -c1-12)"
    fi
  done
done
# **A name the stack no longer carries goes too**, whether or not the build
# still makes it: LIB_RETIRED_GLOBS (deploy/engine-libraries.sh) names the
# engine's `common` library, which an install of the v1.1.1 pin before the
# globs were narrowed carried. It is removed the same way, under the window,
# kept in the backup's lib/ and put back by a rollback.
for g in $LIB_RETIRED_GLOBS; do
  for f in "$LIB_DIR"/$g; do
    [ -e "$f" ] || [ -L "$f" ] || continue
    name=${f##*/}
    LIB_STALE+=("$name")
    if [ -L "$f" ]; then
      stale_links=$((stale_links + 1))
    else
      printf '  %-22s REMOVED  %s\n' "$name" "$(sha256sum < "$f" | cut -c1-12)"
    fi
  done
done
[ "$stale_links" -eq 0 ] || printf '  %-22s %s to remove\n' "(stale links)" "$stale_links"
# **The loader's entry is bootstrap's and is left as it stands**; a box
# missing it gains the entry bootstrap writes, and a rollback removes it.
LDSO_WRITE=0
if [ -e "$LDSO_CONF" ] || [ -L "$LDSO_CONF" ]; then
  printf '  %-22s stands; left as it is\n' "$LDSO_CONF"
else
  # LIB_DIR was judged held closed where it was read; the CUDA directory is
  # judged here, where it would join the entry (deploy/engine-libraries.sh).
  # Unset, it is the toolkit's own library directory.
  cuda_lib_dir
  loader_dir CUDA_LIB_DIR "$CUDA_LIB_DIR"
  printf '  %-22s NEW      %s and %s, then ldconfig\n' "$LDSO_CONF" "$LIB_DIR" "$CUDA_LIB_DIR"
  LDSO_WRITE=1
fi
# **The loop runner's files, each compared with what stands**, the grant as
# computed now: a file the box never held is NEW, and the pycache folder is
# made where absent. A __pycache__ beside the runner, or a pycache folder that
# holds anything, refuses before anything is moved.
LOOP_REFUSAL=$(loop_standing_refusal)
[ -z "$LOOP_REFUSAL" ] || die "$LOOP_REFUSAL"
LOOP_REFUSAL=$(loop_placing_refusal)
[ -z "$LOOP_REFUSAL" ] || die "$LOOP_REFUSAL"
LOOP_GRANT=$(loop_grant "$LOOP_PYTHON" "$LOOP_PYCACHE") \
  || die "the loop runner's grant could not be computed from $LOOP_PYTHON"
LOOP_CHANGED=()
LOOP_PYCACHE_NEW=0
for f in $LOOP_FILES grant; do
  if [ "$f" = grant ]; then
    n=$(printf '%s\n' "$LOOP_GRANT" | sha256sum)
  else
    n=$(sha256sum < "$REPO/loop-runner/$f")
  fi
  n=${n%% *}
  if [ ! -f "$LOOP_DIR/$f" ]; then
    printf '  %-22s NEW      %s\n' "weaver-loop/$f" "${n:0:12}"
    LOOP_CHANGED+=("$f")
    continue
  fi
  d=$(sha256sum < "$LOOP_DIR/$f")
  d=${d%% *}
  if [ "$d" = "$n" ]; then
    printf '  %-22s unchanged\n' "weaver-loop/$f"
  else
    printf '  %-22s CHANGED  %s -> %s\n' "weaver-loop/$f" "${d:0:12}" "${n:0:12}"
    LOOP_CHANGED+=("$f")
  fi
done
# **A retired file standing in the runner's folder is RETIRED**
# (deploy/loop-grant.sh's LOOP_RETIRED, the default loop earlier stacks laid):
# kept in the backup as a changed file is, removed by lay_loop, and put back
# by a rollback.
for f in $LOOP_RETIRED; do
  if [ -e "$LOOP_DIR/$f" ] || [ -L "$LOOP_DIR/$f" ]; then
    printf '  %-22s RETIRED  no loop ships with the stack\n' "weaver-loop/$f"
    LOOP_CHANGED+=("$f")
  fi
done
if [ ! -d "$LOOP_PYCACHE" ]; then
  printf '  %-22s NEW      empty, root:root 0755\n' "weaver-loop-pycache"
  LOOP_PYCACHE_NEW=1
fi
# **The weaver-admin service's units, each as this run would lay it**
# (deploy/admin-service.sh) against what stands in the unit folder.
UNITS_CHANGED=()
for unit in $ADMIN_UNITS; do
  state=$(admin_unit_state "$REPO/deploy/units" "$BIN_DIR" "$unit")
  printf '  %-22s %s\n' "$unit" "$state"
  [ "$state" = unchanged ] || UNITS_CHANGED+=("$unit")
done
# **The connectors and their units** (deploy/connectors.sh): a file that this
# stack laid is replaced where it changed, and one that another install laid
# refuses the update before anything is moved.
CONNECTOR_FILES=$(connector_files "$BUILT" "$REPO/deploy/units") || die "the connectors or their units could not be read"
connector_judge "$CONNECTOR_FILES" "$(read_key "$CONNECTOR_RECORD")" || die "$CONNECTOR_WHY"
for p in "${CONNECTOR_KEPT[@]}"; do printf '  %-22s unchanged\n' "${p##*/}"; done
for p in "${CONNECTOR_LAY[@]}"; do
  if [ -e "$p" ]; then state=CHANGED; else state=NEW; fi
  printf '  %-22s %s\n' "${p##*/}" "$state"
done
# **What --install does to the agents, said before it does it** (#99 area 2
# review, R2): every agent's connector rule is held out of sudo's reading and
# every agent unloaded before any binary is replaced, and the rules come back
# after the verify. A plan moves no rule and unloads nothing. An --install
# runs this plan first, so it says the same before the credential prompt.
say "the install window"
if [ -z "$AGENTS" ]; then
  printf '  no agents: --install holds no connector rule and unloads none\n'
else
  for agent in $AGENTS; do
    printf '  %-12s --install holds /etc/sudoers.d/weaver-%s as .weaver-%s.updating where it stands, then unloads %s; the rule comes back after the verify, and %s is left unloaded\n' \
      "$agent" "$agent" "$agent" "$agent" "$agent"
  done
fi
# **An update removes none of an agent's save points** (weaver-admin-Spec
# section 4, the save points kept). An admin that knows `keep-save-points`
# removes those past the newest ten at the end of a graceful unload, and the
# verify ends in one. An agent made before the verb could be told no number and
# laid no mark, so the verify sets its number first, above all that it holds.
# The installed admin's own bytes say whether it knew the verb, read here
# before any file is replaced.
KEEPS_KNOWN=0
grep -qa keep-save-points "$BIN_DIR/weaver-admin" 2>/dev/null && KEEPS_KNOWN=1
keeps_to_set() { # keeps_to_set AGENT: prints the number to set, or nothing
  local dir manifest lines
  dir=$(territory_of "$1") || exit 1
  manifest="$dir/save-points/save-points.manifest"
  [ "$KEEPS_KNOWN" -eq 0 ] && [ ! -e "$dir/save-points.kept" ] && [ -e "$manifest" ] || return 0
  lines=$(wc -l <"$manifest") || die "$1: its $manifest cannot be read by $OPERATOR_NAME, so how many save points it holds is unknown"
  [ "$lines" -ge 10 ] || return 0
  # One more than it lists: the verify's own unload may add one. 1000 is the
  # highest number that the verb takes.
  if [ "$lines" -ge 1000 ]; then printf '1000'; else printf '%s' $((lines + 1)); fi
}
for agent in $AGENTS; do
  keep=$(keeps_to_set "$agent") || exit 1
  [ -n "$keep" ] || continue
  printf '  %-12s holds ten save points or more, set by nobody: before its verify --install sets the number above them, so none is removed; set your own number or marks afterwards (keep-save-points)\n' "$agent"
  [ "$keep" -lt 1000 ] \
    || printf '  %-12s 1000 is the most an agent keeps, and it lists as many: copy its oldest save points aside first, since those past 1000 are removed\n' "$agent"
done
# A connector that runs is restarted where any of its files changed.
if [ ${#CONNECTOR_LAY[@]} -gt 0 ] && admin_systemd; then
  mapfile -t CONNECTORS_RUN < <(connectors_running)
  [ ${#CONNECTORS_RUN[@]} -eq 0 ] \
    || printf '  --install restarts the connectors that run, so the chat of a running agent is cut for a moment: %s\n' "${CONNECTORS_RUN[*]}"
fi
printf '  --install ends, once verified, by writing the install tuple to %s\n' "$STACK/install-tuple"
[ -z "$AGENTS" ] || printf '  --install moves each agent'"'"'s retired loop/wires.py, where it stands beside no loop/default.py, to loop/default.py beside a cap of 8 before its validate\n'
[ "$INSTALL" -eq 1 ] || printf '  plan only: no rule is moved and no agent unloaded\n'

# **Binaries current is not the same as the box being finished.** A run that
# installed and then died before reconciling leaves every digest matching
# and an agent that will not load, so an early exit here would refuse to
# repair exactly the state a failed run leaves behind. Only a plan run stops
# on this.
if [ ${#CHANGED[@]} -eq 0 ] && [ ${#RETIRED[@]} -eq 0 ] && [ ${#LIB_CHANGED[@]} -eq 0 ] && [ ${#LIB_LINKS[@]} -eq 0 ] && [ ${#LIB_STALE[@]} -eq 0 ] \
  && [ "$LDSO_WRITE" -eq 0 ] && [ ${#LOOP_CHANGED[@]} -eq 0 ] && [ "$LOOP_PYCACHE_NEW" -eq 0 ] \
  && [ ${#UNITS_CHANGED[@]} -eq 0 ] && [ ${#CONNECTOR_LAY[@]} -eq 0 ]; then
  printf '  every deployed binary, engine library, loop runner file, connector and unit already matches the build\n'
  printf '  the SELinux module is not compared: --install loads it again\n'
  if [ "$INSTALL" -eq 0 ]; then
    say "the box is current at $AFTER"
    exit 0
  fi
fi

# ------------------------------------------------ 6. what the install implies
# **Install, then ask the admin that is actually running, agent by agent.**
# `validate` is the oracle and it is cheap, so a schema change this script
# does not know of in advance refuses by name at step 8 and rolls back.
# **No declaration is patched** (#99 area 2 review, K11): the reconcile that
# declared `engine = "none"` where no `weaver-state` stood beside the worker
# could never run, the member being in every install's set, so it is gone
# rather than kept as root code no box reaches.
[ "$INSTALL" -eq 1 ] || { say "plan only. rerun with --install"; exit 0; }

# **Credentials first, on every install path.** Reconcile and verify run admin
# with `sudo -n` as the operator whether or not a binary changed, and no rule
# grants the operator's account those lines without a password (the
# connector's rule names its own user), so a repair run that installs nothing
# needs the credential as much as one that installs everything (Codex on #79).
# **The credential is taken without a password where sudo grants one** (the
# clone proof, 2026-12-01): an account holding NOPASSWD beside a password
# rule is asked a password by `sudo -v` while every `sudo -n <command>` runs,
# so `sudo -n true` is tried first.
{ sudo -n true 2>/dev/null || sudo -v; } || die "--install needs sudo: reconcile and verify run admin as root"
refuse_legacy_units

# ------------------------------------------------------------------ 7. install
ADDED=()
REMOVED=()
LIB_ADDED=()
LDSO_WRITTEN=0
LOOP_TOUCHED=0
LOOP_DIR_NEW=0
# The agent the verify step has loaded right now, empty whenever none is. Every
# rollback from inside that step happens with a worker running, and a restore
# that leaves it running puts the old binaries under a live agent that came up
# on the new ones.
LOADED_AGENT=""
# The save point each agent had before the install, as latest_save_point says it.
declare -A SAVED_BEFORE=()
COMPLETED=0
SHELL_KEY_WRITTEN=0
SHELL_CON_KEYS_WRITTEN=()
# The two keys of the connectors, each kept as it stood before its write.
CONNECTOR_KEYS_WRITTEN=()
declare -A CONNECTOR_KEY_PRIOR=()
CONNECTORS_TOUCHED=0
CONNECTORS_RESTARTED=0
RESTORED=0
INSTALL_DONE=0
BACKUP=""
UNITS_TOUCHED=0
SERVICE_RESTARTED=0
RESTARTS=()
REMOVED_UNITS=()
# The agents whose retired loop/wires.py this run moved, each named before its
# move, so a rollback puts each back for the admin it restores.
LOOPS_MOVED=()

# **An agent laid before several loops holds the retired loop/wires.py**
# (the planning seat's call of 2026-12-17 on #834, weaver-admin-Spec section
# 4): this build's admin refuses that folder at validate, at load and at every
# loop line, so no connector can repair it, and the reconcile below would roll
# the update back. move_retired_loop AGENT moves it, as root, before the
# agent's validate: loop/default.cap holding 8 is written first, as an install
# lays a cap (a temporary file, root:weaver-AGENT 0640, synced, renamed), then
# wires.py is renamed to default.py, its owner, group and mode unchanged for
# admin's judge to read, and the file and the folder are synced. A run killed
# between the two leaves a stray cap, which is no loop, and the next run moves
# again. Only where wires.py stands and default.py does not: where both stand
# it refuses naming the agent and leaves both, and where wires.py does not
# stand it does nothing. A loop/ that is a symlink, or stands and is not a
# folder, refuses naming the agent before anything is looked at inside it.
# **A read-only look comes first**, and only a loop/ it finds in the retired
# layout is named in LOOPS_MOVED, so a rollback never puts back a loop/ this
# run did not find retired: an agent already holding default.py, from an
# earlier update or an install, keeps it whatever fails after. The agent is
# named before the move, and taken off again only on an answer that says
# nothing moved, so a rollback puts back whatever may have moved. **The root step's answer is its last line of standard output**: its
# standard error, and anything sudo writes there ("unable to resolve host"),
# goes to this script's standard error and never into the answer, and an
# answer this script does not know keeps the agent listed, the put-back
# renaming only where default.py stands and wires.py does not.
move_retired_loop() {
  local said answer loop
  loop="$(dirname -- "$ADMIN_BASE")/$1/loop"
  said=$(sudo -n sh -c '
    loop=$1
    present() { [ -e "$1" ] || [ -L "$1" ]; }
    if [ -L "$loop" ]; then echo "refused: loop/ is a symlink"; exit 0; fi
    if present "$loop" && [ ! -d "$loop" ]; then echo "refused: loop/ is not a folder"; exit 0; fi
    present "$loop/wires.py" || { echo neither; exit 0; }
    if present "$loop/default.py"; then echo both; exit 0; fi
    if [ -L "$loop/wires.py" ] || [ ! -f "$loop/wires.py" ]; then echo "refused: loop/wires.py is not a file"; exit 0; fi
    echo retired
  ' sh "$loop") \
    || rollback "$1: its loop/ was not looked at for a retired loop/wires.py: the root step failed, and its error is above"
  answer=${said##*$'\n'}
  case $answer in
    retired) ;;
    neither) return 0 ;;
    both)
      rollback "$1 holds both loop/wires.py, the retired layout's one wire file, and loop/default.py: both are left as they stand, and which one stays is the operator's to choose (HowToDeployANewAgent.md section 4)"
      ;;
    refused:*)
      rollback "$1: its retired loop/wires.py was not moved to loop/default.py: ${answer#refused: }"
      ;;
    *)
      rollback "$1: its loop/ was not looked at for a retired loop/wires.py: the root step answered \"$answer\""
      ;;
  esac
  LOOPS_MOVED+=("$1")
  said=$(sudo -n sh -c '
    loop=$1 group=$2
    present() { [ -e "$1" ] || [ -L "$1" ]; }
    if [ -L "$loop" ]; then echo "refused: loop/ is a symlink"; exit 0; fi
    if present "$loop" && [ ! -d "$loop" ]; then echo "refused: loop/ is not a folder"; exit 0; fi
    present "$loop/wires.py" || { echo neither; exit 0; }
    if present "$loop/default.py"; then echo both; exit 0; fi
    if [ -L "$loop/wires.py" ] || [ ! -f "$loop/wires.py" ]; then echo "refused: loop/wires.py is not a file"; exit 0; fi
    rm -f -- "$loop/.default.cap.partial" || exit 1
    (umask 077 && printf "8\n" > "$loop/.default.cap.partial") || exit 1
    chown "root:$group" -- "$loop/.default.cap.partial" || exit 1
    chmod 0640 -- "$loop/.default.cap.partial" || exit 1
    sync -- "$loop/.default.cap.partial" || exit 1
    mv -T -- "$loop/.default.cap.partial" "$loop/default.cap" || exit 1
    mv -T -- "$loop/wires.py" "$loop/default.py" || exit 1
    sync -- "$loop/default.cap" "$loop/default.py" "$loop" || exit 1
    echo moved
  ' sh "$loop" "weaver-$1") \
    || rollback "$1: its retired loop/wires.py was not moved to loop/default.py: the root step failed, and its error is above"
  answer=${said##*$'\n'}
  case $answer in
    moved)
      printf '  %-12s loop/wires.py moved to loop/default.py beside a cap of 8\n' "$1"
      ;;
    neither)
      unset 'LOOPS_MOVED[-1]'
      ;;
    both)
      unset 'LOOPS_MOVED[-1]'
      rollback "$1 holds both loop/wires.py, the retired layout's one wire file, and loop/default.py: both are left as they stand, and which one stays is the operator's to choose (HowToDeployANewAgent.md section 4)"
      ;;
    refused:*)
      unset 'LOOPS_MOVED[-1]'
      rollback "$1: its retired loop/wires.py was not moved to loop/default.py: ${answer#refused: }"
      ;;
    *)
      rollback "$1: its retired loop/wires.py may not have moved to loop/default.py: the root step answered \"$answer\""
      ;;
  esac
}

# **unmove_retired_loop AGENT puts back what move_retired_loop moved**, for
# the admin a rollback restores, which reads wires.py alone: default.py goes
# back to wires.py where wires.py does not stand, and the cap and any
# temporary cap go, the folder synced. A move killed part way is put back
# the same way. A loop/ that is a symlink or not a folder is left as it
# stands.
unmove_retired_loop() {
  sudo -n sh -c '
    loop=$1
    present() { [ -e "$1" ] || [ -L "$1" ]; }
    { [ -d "$loop" ] && [ ! -L "$loop" ]; } || exit 0
    if present "$loop/default.py" && ! present "$loop/wires.py"; then
      mv -T -- "$loop/default.py" "$loop/wires.py" || exit 1
    fi
    rm -f -- "$loop/default.cap" "$loop/.default.cap.partial" || exit 1
    sync -- "$loop" || exit 1
  ' sh "$(dirname -- "$ADMIN_BASE")/$1/loop"
}

# **latest_save_point AGENT: the save point its next load restores**, as
# `NAME VERSION`, the version its stamp carries, and nothing where the agent
# has none. The manifest is read as admin reads it: an unended last line is no
# line, an empty one is passed over, and the highest ordinal is the latest.
# Answers 1 where a line or that file does not read, which the agent's load
# refuses by itself.
latest_save_point() {
  local dir name stamp
  dir=$(territory_of "$1")/save-points || return 1
  sudo test -f "$dir/save-points.manifest" || return 0
  name=$(sudo cat -- "$dir/save-points.manifest" | python3 -Ic 'import json, re, sys
text = sys.stdin.buffer.read().decode()
lines = [json.loads(line) for line in text[:text.rfind("\n") + 1].split("\n") if line.strip()]
if lines:
    name = max(lines, key=lambda line: line["ordinal"])["name"]
    sys.exit(1) if not re.fullmatch(r"[0-9A-Za-z-]+\.save-point", name) else print(name)' 2>/dev/null) || return 1
  [ -n "$name" ] || return 0
  stamp=$(sudo head -n 1 -- "$dir/$name") || return 1
  printf '%s' "$stamp" | python3 -Ic 'import json, sys
version = json.load(sys.stdin)["weaver-save-point"]
sys.exit(1) if type(version) is not int else print(sys.argv[1], version)' "$name" 2>/dev/null || return 1
}
# The versions of a save point that the admin of this tree reads.
save_point_versions() {
  sed -nE 's/^pub const SAVE_POINT_VERSION[A-Z_]*: u64 = ([0-9]+);$/\1/p' "$REPO/crates/weaver-admin/src/save_points.rs" 2>/dev/null || true
}

# **Each agent goes back to the save point it had before this run**, before
# any file goes back (the planning seat's word of 2026-12-30). The verify's
# unload takes a save point with the installed build, and where that is of
# another version than the one before it, the build put back does not read it
# and refuses the agent's every load. The admin that stands now reads both, so
# it names the earlier one again. The verify's run had no turn, so nothing is
# lost by it, and its save point's file stays.
# **An agent that had none before starts empty again**, as it would have: its
# manifest is copied beside itself, and the one that stands is emptied, which
# both builds read as a first load. No manifest at all beside a save point is
# refused by a load. Nothing is deleted.
return_save_points() {
  local agent now before said manifest aside bad=0
  for agent in "${!SAVED_BEFORE[@]}"; do
    before=${SAVED_BEFORE[$agent]}
    now=$(latest_save_point "$agent") || now=unread
    [ "$now" != "$before" ] || continue
    [ "${now#* }" != "${before#* }" ] || continue
    if [ -n "$before" ]; then
      said=$(printf '{"save_point":"%s"}\n' "${before% *}" \
        | sudo -n WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$BIN_DIR/weaver-admin" restore "$agent" 2>&1) || true
      case $(printf '%s\n' "$said" | sed -n '$p') in
        '{"kind":"restore_named",'*)
          printf '  %s goes back to its save point %s, since the build put back does not read the one this run took\n' "$agent" "${before% *}" >&2
          continue ;;
      esac
      printf '%s\n' "$said" | sed 's/^/  admin: /' >&2
    elif [ "$now" != unread ]; then
      manifest=$(territory_of "$agent")/save-points/save-points.manifest
      aside=$manifest.set-aside-$(date -u +%Y%m%dT%H%M%SZ)
      if ! sudo test -e "$aside" && sudo cp -a -- "$manifest" "$aside" && sudo truncate -s 0 -- "$manifest"; then
        printf '  %s had no save point before this run, so its next load starts empty again. The one this run took stays as %s, and its manifest as %s\n' "$agent" "${now% *}" "$aside" >&2
        continue
      fi
      printf '  FAILED: %s had no save point before this run, and the one this run took (%s) may not load with the build put back. To let it start empty as before, copy %s beside itself, then empty it with truncate -s 0. Do not remove it: a load refuses a save point with no manifest.\n' \
        "$agent" "${now% *}" "$manifest" >&2
      bad=1
      continue
    fi
    printf '  FAILED: the latest save point of %s is one of this run (%s), which the build put back may not read. It had %s before. Name a save point of the earlier build with weaver-admin restore before the next load.\n' \
      "$agent" "$now" "${before:-none}" >&2
    bad=1
  done
  return "$bad"
}

# **keep_copy FILE KEPT: one file or link into the backup, whole or not at
# all.** The restore reads a name in the backup as a copy it may put back. So
# a copy takes its name only once it is whole: one that ends part way, on a
# full disk or a stop, leaves `KEPT.part`, which the restore never reads.
keep_copy() {
  sudo cp -a -- "$1" "$2.part" && sudo mv -T -- "$2.part" "$2"
}

# **A rollback restores only the binaries this run actually replaced.** A
# death inside the install loop leaves later members never backed up and
# never touched, so restoring them from a backup that does not hold them
# would fail the restore itself.
# **The restore is best-effort across every member, not until the first
# failure.** It is the last line of defence, and `set -e` abandoning it
# halfway leaves a box in a state neither the old stack nor the new one -
# which a mid-loop test produced: the first member back, the second left
# new, and the run reporting only the failure that stopped it.
restore() {
  [ "$RESTORED" -eq 0 ] || return 0
  RESTORED=1
  local failed=0
  # **The running agent goes down before the files move under it.** A load that
  # succeeded and then failed its read-back left a worker serving while the
  # binaries it was exec'd from were put back, so the box ran an agent that
  # matched nothing on disk. It is not reloaded: a verified agent is left
  # unloaded by the normal path too, and bringing one up on restored binaries
  # is a load this script was not asked to perform.
  if [ -n "$LOADED_AGENT" ]; then
    printf '  unloading %s before the restore\n' "$LOADED_AGENT" >&2
    unload_verified "$LOADED_AGENT" \
      || { printf '  %s WOULD NOT UNLOAD. It is still serving, and the files below go back under it. Unload it by hand before loading anything.\n' "$LOADED_AGENT" >&2; failed=1; }
    LOADED_AGENT=""
  fi
  return_save_points || failed=1
  if [ "$INSTALL_DONE" -eq 1 ] && [ -n "$BACKUP" ]; then
    printf '  rolling the binaries back from %s\n' "$BACKUP" >&2
    # **What the box never held is removed rather than restored.** Leaving it
    # would put this run's own half-finished work on a box the rollback claims
    # to have returned to where it started.
    for b in "${ADDED[@]}"; do
      printf '  removing %s, which the box did not hold before this run\n' "$b" >&2
      sudo rm -f "$BIN_DIR/$b" \
        || { printf '  FAILED to remove %s\n' "$b" >&2; failed=1; }
    done
    for b in "${REMOVED[@]}"; do
      printf '  putting back %s, which this run removed\n' "$b" >&2
      sudo cp -a --remove-destination -- "$BACKUP/$b" "$BIN_DIR/$b" \
        || { printf '  FAILED to put back %s\n' "$b" >&2; failed=1; }
    done
    for b in "${CHANGED[@]}"; do
      # Never backed up is never replaced, so there is nothing to put back.
      # **Asked with the privilege that made it**: the backup directory is
      # root's, so an unprivileged test read every entry as absent and the
      # restore silently put nothing back.
      sudo test -f "$BACKUP/$b" || continue
      mode=0755
      [ "$b" = busybox.applets ] && mode=0644
      sudo install -o root -g root -m "$mode" "$BACKUP/$b" "$BIN_DIR/$b" \
        || { printf '  FAILED to restore %s\n' "$b" >&2; failed=1; }
    done
    # **The engine's libraries go back as the binaries do**: a name the box
    # never held is removed, and every name this run replaced is put back
    # from the backup's lib/, links as links. A name never reached was never
    # backed up, so there is nothing to put back.
    for f in "${LIB_ADDED[@]}"; do
      printf '  removing %s, which the library directory did not hold before this run\n' "$f" >&2
      sudo rm -f -- "$LIB_DIR/$f" \
        || { printf '  FAILED to remove %s\n' "$LIB_DIR/$f" >&2; failed=1; }
    done
    for f in "${LIB_CHANGED[@]}" "${LIB_LINKS[@]}" "${LIB_STALE[@]}"; do
      sudo test -e "$BACKUP/lib/$f" || sudo test -L "$BACKUP/lib/$f" || continue
      sudo cp -a --remove-destination -- "$BACKUP/lib/$f" "$LIB_DIR/$f" \
        || { printf '  FAILED to restore %s\n' "$LIB_DIR/$f" >&2; failed=1; }
    done
  fi
  # **The loop runner's files go back as the binaries do**: a file the box
  # held is put back from the backup, one it never held is removed, any stage
  # this run left is removed, and a folder this run made goes once empty.
  if [ "$LOOP_TOUCHED" -eq 1 ]; then
    for f in "${LOOP_CHANGED[@]}"; do
      if sudo test -f "$BACKUP/weaver-loop/$f"; then
        sudo cp -a --remove-destination -- "$BACKUP/weaver-loop/$f" "$LOOP_DIR/$f" \
          || { printf '  FAILED to restore %s\n' "$LOOP_DIR/$f" >&2; failed=1; }
      else
        printf '  removing %s, which the box did not hold before this run\n' "$LOOP_DIR/$f" >&2
        sudo rm -f -- "$LOOP_DIR/$f" \
          || { printf '  FAILED to remove %s\n' "$LOOP_DIR/$f" >&2; failed=1; }
      fi
    done
    for f in $LOOP_FILES grant; do
      sudo rm -f -- "$LOOP_DIR/.$f.new" \
        || { printf '  FAILED to remove %s\n' "$LOOP_DIR/.$f.new" >&2; failed=1; }
    done
    [ "$LOOP_DIR_NEW" -eq 0 ] || sudo rmdir -- "$LOOP_DIR" \
      || { printf '  FAILED to remove %s\n' "$LOOP_DIR" >&2; failed=1; }
    [ "$LOOP_PYCACHE_NEW" -eq 0 ] || sudo rmdir -- "$LOOP_PYCACHE" \
      || { printf '  FAILED to remove %s\n' "$LOOP_PYCACHE" >&2; failed=1; }
  fi
  # **The connectors go back as the binaries do**, and their units with them.
  if [ "$CONNECTORS_TOUCHED" -eq 1 ]; then
    for p in "${CONNECTOR_LAY[@]}"; do
      sudo rm -f -- "${p%/*}/.${p##*/}.new" \
        || { printf '  FAILED to remove %s\n' "${p%/*}/.${p##*/}.new" >&2; failed=1; }
      if sudo test -f "$BACKUP/connectors/${p##*/}"; then
        sudo cp -a --remove-destination -- "$BACKUP/connectors/${p##*/}" "$p" \
          || { printf '  FAILED to restore %s\n' "$p" >&2; failed=1; }
      else
        printf '  removing %s, which the box did not hold before this run\n' "$p" >&2
        sudo rm -f -- "$p" || { printf '  FAILED to remove %s\n' "$p" >&2; failed=1; }
      fi
    done
  fi
  # What was put back or left standing takes its label again, before the
  # service starts on it.
  if [ "$INSTALL_DONE" -eq 1 ]; then
    label_selinux || { printf '  FAILED to label the folders for SELinux\n' >&2; failed=1; }
  fi
  # **The service's units go back as the binaries do**: a unit the box held
  # is put back from the backup, one it never held is removed, and systemd
  # reads what stands again. A service this run restarted runs the binary
  # put back, restarted again where it runs.
  if [ "$UNITS_TOUCHED" -eq 1 ]; then
    for unit in "${UNITS_CHANGED[@]}"; do
      sudo rm -f -- "$ADMIN_UNIT_DIR/.$unit.new" \
        || { printf '  FAILED to remove %s\n' "$ADMIN_UNIT_DIR/.$unit.new" >&2; failed=1; }
      if sudo test -f "$BACKUP/units/$unit"; then
        sudo cp -a --remove-destination -- "$BACKUP/units/$unit" "$ADMIN_UNIT_DIR/$unit" \
          || { printf '  FAILED to restore %s\n' "$ADMIN_UNIT_DIR/$unit" >&2; failed=1; }
      else
        # **One this run laid new is stopped and disabled while its file
        # stands**, since systemd cannot name a unit whose file is gone, and
        # is restarted by nothing below.
        if admin_systemd && sudo test -f "$ADMIN_UNIT_DIR/$unit"; then
          sudo systemctl disable --now -- "$unit" \
            || { printf '  FAILED to stop and disable %s\n' "$unit" >&2; failed=1; }
        fi
        REMOVED_UNITS+=("$unit")
        printf '  removing %s, which the box did not hold before this run\n' "$ADMIN_UNIT_DIR/$unit" >&2
        sudo rm -f -- "$ADMIN_UNIT_DIR/$unit" \
          || { printf '  FAILED to remove %s\n' "$ADMIN_UNIT_DIR/$unit" >&2; failed=1; }
      fi
    done
  fi
  if admin_systemd && { [ "$UNITS_TOUCHED" -eq 1 ] || [ "$SERVICE_RESTARTED" -eq 1 ] || [ "$CONNECTORS_TOUCHED" -eq 1 ]; }; then
    sudo systemctl daemon-reload \
      || { printf '  FAILED: systemctl daemon-reload\n' >&2; failed=1; }
    # **The units come back to what ran before the step, on what was put
    # back** (#667's review). A unit enable_admin_service read active before
    # its first step is restarted where the step restarted it or it no longer
    # reads active: restarted rather than try-restarted, since a failed step
    # can leave one stopped or failed, where try-restart does nothing, and a
    # unit the step left running untouched is not restarted for nothing. A
    # unit that did not run before and runs now was started by the step, on
    # what this run installed, so it is stopped. Then each restarted unit
    # must settle (deploy/admin-service.sh). **Where the read of what ran
    # before is not whole** (a signal during it, a manager that printed no
    # state), nothing is stopped, and the units the step restarted are
    # try-restarted onto what was put back, as before that read existed. Where
    # the step restarted nothing, no binary or unit changed, so a unit it
    # started runs what the box holds and is left running, enabled as the
    # stack lays it where both accounts stand. A unit this run laid where the
    # box held none was disabled, stopped and removed above.
    # The step counts as having restarted its units from the moment it
    # issued their try-restart (ADMIN_RESTART_ISSUED), so a step refused
    # before that, at its daemon-reload, has the rollback restart nothing.
    # **The socket is never stopped where the service ran before**: the
    # service Requires= it, so the socket's stop would stop the service too,
    # and nothing below would start it again.
    again=() halt=()
    if [ "$SERVICE_RESTARTED" -eq 1 ] && [ "$ADMIN_RESTART_ISSUED" -ne 1 ]; then
      :
    elif [ "$SERVICE_RESTARTED" -eq 1 ] && [ "$ADMIN_BEFORE_READ" -ne 1 ]; then
      for unit in "${RESTARTS[@]}"; do
        case " ${REMOVED_UNITS[*]} " in *" $unit "*) ;; *) again+=("$unit") ;; esac
      done
      if [ ${#again[@]} -gt 0 ]; then
        sudo systemctl try-restart "${again[@]}" \
          || { printf '  FAILED to restart %s on what was put back\n' "${again[*]}" >&2; failed=1; }
      fi
      again=()
    elif [ "$SERVICE_RESTARTED" -eq 1 ]; then
      for unit in $ADMIN_UNITS; do
        case " ${REMOVED_UNITS[*]} " in *" $unit "*) continue ;; esac
        now=$(sudo systemctl is-active "$unit") || :
        case " ${ADMIN_ACTIVE_BEFORE[*]} " in
          *" $unit "*)
            case " ${RESTARTS[*]} " in
              *" $unit "*) again+=("$unit") ;;
              *) [ "$now" = active ] || again+=("$unit") ;;
            esac
            ;;
          *)
            # A unit that did not run before is stopped where the step
            # started it, whatever it reads now (activating, in systemd's
            # restart wait, is a retry only a stop cancels), or where it reads
            # anything but inactive or failed: a service a connection
            # activated through the socket in the step runs the binary being
            # rolled back, and the next connection starts what was put back.
            if [ "$ADMIN_START_ISSUED" -eq 1 ] || { [ -n "$now" ] && [ "$now" != inactive ] && [ "$now" != failed ]; }; then
              served_before=0
              case " ${ADMIN_ACTIVE_BEFORE[*]} " in *" weaver-admin.service "*) served_before=1 ;; esac
              [ "$unit" = weaver-admin.socket ] && [ "$served_before" -eq 1 ] || halt+=("$unit")
            fi
            ;;
        esac
      done
    fi
    if [ ${#halt[@]} -gt 0 ]; then
      sudo systemctl stop "${halt[@]}" \
        || { printf '  FAILED to stop %s, which the step started on what this run installed\n' "${halt[*]}" >&2; failed=1; }
    fi
    if [ ${#again[@]} -gt 0 ]; then
      if sudo systemctl restart "${again[@]}"; then
        admin_settled "${again[@]}" \
          || { printf '  FAILED: %s did not settle on what was put back, named above\n' "${again[*]}" >&2; failed=1; }
      else
        printf '  FAILED to restart %s on what was put back\n' "${again[*]}" >&2; failed=1
      fi
    fi
  fi
  # Each connector that ran before this run's restart runs the program put back.
  if [ "$CONNECTORS_RESTARTED" -eq 1 ]; then
    return_connectors || { printf '  FAILED to restart the connectors on what was put back\n' >&2; failed=1; }
  fi
  # The loader's entry this run wrote goes, and the cache is rebuilt over
  # what now stands, whenever this run touched either.
  if [ "$LDSO_WRITTEN" -eq 1 ]; then
    printf '  removing %s, which this run wrote\n' "$LDSO_CONF" >&2
    sudo rm -f -- "$LDSO_CONF" \
      || { printf '  FAILED to remove %s\n' "$LDSO_CONF" >&2; failed=1; }
  fi
  if [ "$LDSO_WRITTEN" -eq 1 ] || { [ "$INSTALL_DONE" -eq 1 ] && [ $(( ${#LIB_CHANGED[@]} + ${#LIB_LINKS[@]} + ${#LIB_STALE[@]} )) -gt 0 ]; }; then
    sudo ldconfig || { printf '  FAILED to rebuild the loader cache with ldconfig\n' >&2; failed=1; }
  fi
  # **The key this run wrote goes whether or not binaries were installed**
  # (Codex on #177): the repair path writes it with nothing installed, so its
  # removal stands outside the binaries' rollback.
  if [ "$SHELL_KEY_WRITTEN" -eq 1 ]; then
    printf '  removing the stack record'"'"'s shell-binary, which this run wrote\n' >&2
    sudo rm -f "$STACK/shell-binary" \
      || { printf '  FAILED to remove %s\n' "$STACK/shell-binary" >&2; failed=1; }
  fi
  local shell_con_key
  for shell_con_key in "${SHELL_CON_KEYS_WRITTEN[@]}"; do
    printf '  removing the stack record'"'"'s %s, which this run wrote\n' "$shell_con_key" >&2
    sudo rm -f "$STACK/$shell_con_key" \
      || { printf '  FAILED to remove %s\n' "$STACK/$shell_con_key" >&2; failed=1; }
  done
  # The connectors' keys this run wrote go back to what they held, or go.
  local key
  for key in "${CONNECTOR_KEYS_WRITTEN[@]}"; do
    if [ -n "${CONNECTOR_KEY_PRIOR[$key]}" ]; then
      printf '  putting back the stack record'"'"'s %s\n' "$key" >&2
      { printf '%s\n' "${CONNECTOR_KEY_PRIOR[$key]}" | sudo tee "$STACK/$key" >/dev/null; } \
        || { printf '  FAILED to put back %s\n' "$STACK/$key" >&2; failed=1; }
    else
      printf '  removing the stack record'"'"'s %s, which this run wrote\n' "$key" >&2
      sudo rm -f "$STACK/$key" \
        || { printf '  FAILED to remove %s\n' "$STACK/$key" >&2; failed=1; }
    fi
  done
  # **Each retired loop this run moved goes back** for the restored admin.
  for agent in "${LOOPS_MOVED[@]}"; do
    printf '  putting back %s loop/wires.py, which this run moved to loop/default.py\n' "$agent" >&2
    unmove_retired_loop "$agent" \
      || { printf '  FAILED to put back %s loop/wires.py\n' "$agent" >&2; failed=1; }
  done
  if [ "$failed" -ne 0 ]; then
    printf '  RESTORE INCOMPLETE - inspect %s, %s and %s by hand\n' "$BIN_DIR" "$LIB_DIR" "$BACKUP" >&2
    printf '  and check with weaver-admin that no agent is still loaded\n' >&2
  fi
  return 0
}

rollback() {
  restore
  die "$1"
}

# **An abort that never reached `rollback` still has to restore.** The
# pipefail defect exited on `set -e`, so none of the rollback paths ran and
# the box was left with new binaries and an unloadable agent. A rollback
# reachable only from the failures this script predicted is not a rollback.
#
# **The trap is armed before the first binary moves**, not after the loop:
# a `sudo install` that fails on the fourth of six would otherwise exit with
# three replaced and nothing registered to put them back.
# **A held connector rule comes back on every path** (#99 area 2 review,
# R2): success puts the rules back after the verify, and this trap puts back
# any still held after a rollback, a refusal, or an INT, TERM or HUP, each
# of which runs the same conclusion. A SIGKILL or a host stop runs no trap, and
# the next --install refuses on the `.updating` name it left.
# **A signal during the conclusion is held, not obeyed** (Codex on #126,
# round 6): an `exit` trap firing inside this one leaves at once, the EXIT
# trap never re-run, with the unload unawaited and the restore and the rules
# cut short. From its first line every later INT, TERM or HUP prints one line
# and the conclusion goes on; the exit code stays the first one's. Caught,
# not ignored, so the children it forks (the joined force, the installs, the
# rules' moves) keep their default dispositions. **errexit is off inside
# the trap** (the once-over of 2026-10-12): a Ctrl-C reaches the whole
# process group, so the `sleep` the wait sits in dies with 130, and on a
# hangup every write to stderr fails; either status would end the trap
# under `set -e` with nothing concluded.
#
# **A signal concludes the run itself and never by leaving to the EXIT trap**
# (measured 2026-12-29): a second signal, which a dropped connection sends,
# or one behind a command that failed, can arrive once the EXIT trap has
# begun and before its handlers stand. An `exit` there left at once and put
# nothing back, the connector's rules among it. `leave` runs the whole
# conclusion, so whichever of the two is cut short, the other completes it.
leave() {
  conclude "$1"
  trap - EXIT
  exit "$1"
}
on_exit() {
  conclude "$?"
}
conclude() {
  local rc=$1
  set +e
  trap 'printf "  the run is concluding; a signal now is held until the restore is done\n" >&2' INT TERM HUP
  conclude_pending_unload
  # **A run that wrote the shell's key restores too** (#29, Codex on #177):
  # a repair-only run installs nothing and may still write it, and restore's
  # binary branch stays guarded by INSTALL_DONE, so such a restore removes
  # the key and touches no binary.
  if [ "$COMPLETED" -eq 0 ] && { [ "$INSTALL_DONE" -eq 1 ] || [ "$SHELL_KEY_WRITTEN" -eq 1 ] || [ ${#SHELL_CON_KEYS_WRITTEN[@]} -gt 0 ] || [ ${#CONNECTOR_KEYS_WRITTEN[@]} -gt 0 ] || [ ${#LOOPS_MOVED[@]} -gt 0 ]; }; then
    printf '\n  the run did not complete (exit %d)\n' "$rc" >&2
    restore
  fi
  if [ ${#HELD_RULES[@]} -gt 0 ]; then
    restore_rules >&2 \
      || printf '  CONNECTOR RULES NOT ALL RESTORED: each named above is still held under its .updating name; put it back by hand\n' >&2
  fi
}
SUDOERS_D=/etc/sudoers.d
HELD_RULES=()
trap on_exit EXIT
trap 'leave 129' HUP
trap 'leave 130' INT
trap 'leave 143' TERM

# **The connector's rules are held out for the install window** (#99 area 2
# review, R2), as decommission.sh holds them for its snapshot: each
# `/etc/sudoers.d/weaver-<agent>` is renamed within the directory to
# `.weaver-<agent>.updating`, a dot-name sudo's includedir never reads, so no
# connector can start a load while the binaries move. Each is registered in
# HELD_RULES (`held|rule`) before it moves, so a run stopped between the two
# finds it either still in place or held, and puts back the held one.
# restore_rules: moves every registered rule that is held back to its name.
# One whose name a rule stands at again is left held and named, never
# written over. Answers 1 where any is left.
restore_rules() {
  local entry held rule failed=0
  local -a left=()
  for entry in "${HELD_RULES[@]}"; do
    held=${entry%%|*}; rule=${entry##*|}
    # Registered and never moved, or already put back: nothing is held.
    sudo test -e "$held" || continue
    if sudo test -e "$rule" || sudo test -L "$rule"; then
      printf '  %s stands again beside the held %s, so the held rule is left for you to judge\n' "$rule" "$held"
      failed=1; left+=("$entry"); continue
    fi
    if sudo mv -T -- "$held" "$rule"; then
      printf '  restored %s\n' "$rule"
    else
      printf '  FAILED to restore %s from %s\n' "$rule" "$held"
      failed=1; left+=("$entry")
    fi
  done
  HELD_RULES=("${left[@]}")
  return "$failed"
}

# **The window is said once**: step 5's preview said what follows, and this
# reports each rule held and each agent unloaded under a header of its own.
# With no agent there is nothing to report. A second "the install window"
# header over the preview's own "no agents" body printed on every install
# of a box with no agent (2026-11-09).
[ -z "$AGENTS" ] || say "holding the connector rules, unloading the agents"
# **A held name already standing refuses before any rule moves**: it is a rule
# an earlier run held and never put back (a SIGKILL or a host stop, which run
# no trap), and `mv -T` would write over it.
for agent in $AGENTS; do
  held="$SUDOERS_D/.weaver-$agent.updating"
  if sudo test -e "$held" || sudo test -L "$held"; then
    die "$held already stands: an earlier run of this script or of create-agent.sh held $SUDOERS_D/weaver-$agent there and ended without putting it back (a SIGKILL or a host stop). Judge it against $SUDOERS_D/weaver-$agent, put the right one back by hand, then rerun"
  fi
done
for agent in $AGENTS; do
  rule="$SUDOERS_D/weaver-$agent"
  held="$SUDOERS_D/.weaver-$agent.updating"
  if ! sudo test -e "$rule"; then
    printf '  %-12s no connector rule at %s to hold\n' "$agent" "$rule"
    continue
  fi
  HELD_RULES+=("$held|$rule")
  # A move that failed held nothing, so what stands held is another run's.
  sudo mv -T -- "$rule" "$held" || { unset 'HELD_RULES[-1]'; rollback "cannot hold $rule as $held"; }
  printf '  %-12s held %s as %s\n' "$agent" "$rule" "$held"
done
# **Every agent is unloaded before any binary is replaced**: an agent left
# running would serve on until its next unload from files the install moved
# under it. An unload admin refuses rolls back, the rules put back.
for agent in $AGENTS; do
  unload_verified "$agent" \
    || rollback "$agent: the unload before the install did not answer unloaded, so it would run on under the binaries this install replaces"
  printf '  %-12s unloaded\n' "$agent"
done
# **A save point this build does not read refuses here, before any file moves**
# (the planning seat's word of 2026-12-30): a later build took it, and this
# one would refuse the agent's load after the install. Asked after the
# unloads, which take the last save points of the build that stands.
READS=" $(save_point_versions | tr '\n' ' ')"
[ -n "${READS// /}" ] || rollback "the versions of a save point this tree reads are not found in crates/weaver-admin/src/save_points.rs"
declare -A SAVED_NOW=()
for agent in $AGENTS; do
  SAVED_NOW[$agent]=$(latest_save_point "$agent") || {
    printf '  %-12s its latest save point does not read, which its load will name\n' "$agent"
    unset "SAVED_NOW[$agent]"
    continue
  }
  [ -n "${SAVED_NOW[$agent]}" ] || continue
  version=${SAVED_NOW[$agent]#* }
  case "$READS" in
    *" $version "*) ;;
    *) rollback "$agent: its latest save point ${SAVED_NOW[$agent]% *} is of version $version, and the build this installs reads only$READS- a later build took it. Name a save point from before the update with weaver-admin restore $agent (deploy/HowToDeployANewAgent.md section 5), then rerun. What the agent did since then is not in it." ;;
  esac
done
for agent in "${!SAVED_NOW[@]}"; do SAVED_BEFORE[$agent]=${SAVED_NOW[$agent]}; done

if [ ${#CHANGED[@]} -gt 0 ] || [ ${#RETIRED[@]} -gt 0 ] || [ ${#LIB_CHANGED[@]} -gt 0 ] || [ ${#LIB_LINKS[@]} -gt 0 ] || [ ${#LIB_STALE[@]} -gt 0 ] \
  || [ "$LDSO_WRITE" -eq 1 ] || [ ${#LOOP_CHANGED[@]} -gt 0 ] || [ "$LOOP_PYCACHE_NEW" -eq 1 ] \
  || [ ${#UNITS_CHANGED[@]} -gt 0 ] || [ ${#CONNECTOR_LAY[@]} -gt 0 ]; then
  say "install"
  # **Exclusive, not merely named.** A seconds-resolution name with
  # `mkdir -p` lets two runs in one second share a directory, and the
  # second run's copies would then be what the first run's rollback
  # restores. `mktemp -d` creates or fails.
  # Beside the bin directory, under the install prefix the stack record names.
  BACKUP=$(sudo mktemp -d "$(dirname "$BIN_DIR")/backup-$(date +%Y%m%dT%H%M%S)-XXXXXX")
  # State may change from the next line on, so the trap's condition is
  # armed before it does rather than after the loop closes.
  INSTALL_DONE=1
  for b in "${CHANGED[@]}"; do
    # **A binary the box has never held has nothing to back up**, and `cp`
    # refusing a source that is not there would abort the install mid-loop.
    # Its undo is removal rather than restoration, so it is recorded as such.
    if [ -f "$BIN_DIR/$b" ]; then
      keep_copy "$BIN_DIR/$b" "$BACKUP/$b"
    else
      ADDED+=("$b")
    fi
    # The applet list is data, every other member a program.
    mode=0755
    [ "$b" = busybox.applets ] && mode=0644
    sudo install -o root -g root -m "$mode" "$BUILT/$b" "$BIN_DIR/$b"
    printf '  installed %s\n' "$b"
  done
  for b in "${RETIRED[@]}"; do
    keep_copy "$BIN_DIR/$b" "$BACKUP/$b"
    REMOVED+=("$b")
    sudo rm -f "$BIN_DIR/$b"
    printf '  removed %s, which this stack no longer builds\n' "$b"
  done
  # **The engine's libraries, under the same window and the same backup**:
  # each name this run replaces is kept in the backup's lib/ first, a name
  # the box never held is recorded for removal, and each is placed by
  # `install_library` (deploy/engine-libraries.sh), a new file in place of
  # the old rather than the old one rewritten under a mapping, root's from
  # the moment it has a name. The versioned files go before the links, so no
  # link names a file not yet carried, and the names the build no longer
  # makes go last.
  if [ $(( ${#LIB_CHANGED[@]} + ${#LIB_LINKS[@]} + ${#LIB_STALE[@]} )) -gt 0 ]; then
    sudo install -d -o root -g root -m 0700 "$BACKUP/lib"
    for f in "${LIB_CHANGED[@]}" "${LIB_LINKS[@]}"; do
      if [ -e "$LIB_DIR/$f" ] || [ -L "$LIB_DIR/$f" ]; then
        keep_copy "$LIB_DIR/$f" "$BACKUP/lib/$f"
      else
        LIB_ADDED+=("$f")
      fi
      install_library "$SYS_OUT/$f" "$LIB_DIR/$f"
      printf '  installed %s\n' "$f"
    done
    for f in "${LIB_STALE[@]}"; do
      keep_copy "$LIB_DIR/$f" "$BACKUP/lib/$f"
      sudo rm -f -- "$LIB_DIR/$f"
      printf '  removed %s, which the build no longer makes\n' "$f"
    done
  fi
  if [ "$LDSO_WRITE" -eq 1 ]; then
    # Set before the write, so a write that ends the run part way leaves
    # restore() removing an entry this run may have written.
    LDSO_WRITTEN=1
    printf '%s\n%s\n' "$LIB_DIR" "$CUDA_LIB_DIR" | sudo tee "$LDSO_CONF" >/dev/null
    sudo chmod 0644 "$LDSO_CONF"
    printf '  wrote %s (%s, %s)\n' "$LDSO_CONF" "$LIB_DIR" "$CUDA_LIB_DIR"
  fi
  # **The loop runner's files, under the same window and the same backup**:
  # each file this run replaces is kept in the backup's weaver-loop/ first,
  # and the folders this run makes are recorded, so a rollback puts back what
  # stood and removes what did not.
  if [ ${#LOOP_CHANGED[@]} -gt 0 ] || [ "$LOOP_PYCACHE_NEW" -eq 1 ]; then
    sudo install -d -o root -g root -m 0700 "$BACKUP/weaver-loop"
    [ -d "$LOOP_DIR" ] || LOOP_DIR_NEW=1
    for f in "${LOOP_CHANGED[@]}"; do
      if [ -f "$LOOP_DIR/$f" ]; then
        sudo cp -a -- "$LOOP_DIR/$f" "$BACKUP/weaver-loop/$f"
      fi
    done
    # Set before the laying, so one that ends the run part way is undone.
    LOOP_TOUCHED=1
    lay_loop "$REPO/loop-runner" "$LOOP_GRANT"
    printf '  laid %s (%s grant) and %s\n' "$LOOP_DIR" "$LOOP_FILES" "$LOOP_PYCACHE"
  fi
  # **The weaver-admin service's units, under the same window and the same
  # backup**: each unit this run replaces is kept in the backup's units/
  # first, and one the box never held is removed by a rollback. systemd reads
  # them before the verify, with the service's restart (below).
  if [ ${#UNITS_CHANGED[@]} -gt 0 ]; then
    sudo install -d -o root -g root -m 0700 "$BACKUP/units"
    # **Every copy before any laying**, so a laying that fails part way finds
    # each unit the box held in the backup, and removes only one it never
    # held. One the box never held has no copy.
    for unit in "${UNITS_CHANGED[@]}"; do
      if [ -f "$ADMIN_UNIT_DIR/$unit" ]; then
        sudo cp -a -- "$ADMIN_UNIT_DIR/$unit" "$BACKUP/units/$unit"
      fi
    done
    # Set before the laying, so one that ends the run part way is undone.
    UNITS_TOUCHED=1
    for unit in "${UNITS_CHANGED[@]}"; do
      lay_admin_unit "$REPO/deploy/units" "$BIN_DIR" "$unit" || rollback "$ADMIN_UNIT_DIR/$unit could not be laid"
      printf '  laid %s\n' "$ADMIN_UNIT_DIR/$unit"
    done
  fi
  # **The connectors and their units, under the same window and the same
  # backup**, every copy before any laying. They are neither enabled nor
  # started here. One that runs is restarted below.
  if [ ${#CONNECTOR_LAY[@]} -gt 0 ]; then
    sudo install -d -o root -g root -m 0700 "$BACKUP/connectors"
    for p in "${CONNECTOR_LAY[@]}"; do
      [ ! -f "$p" ] || sudo cp -a -- "$p" "$BACKUP/connectors/${p##*/}"
    done
    CONNECTORS_TOUCHED=1
    lay_connectors "$BUILT" "$REPO/deploy/units" "${CONNECTOR_LAY[@]}" || rollback "a connector or a unit of them could not be laid"
    connectors_stand "$CONNECTOR_FILES" || rollback "a connector or a unit of them is not the one this run built, named above"
    printf '  laid %s\n' "${CONNECTOR_LAY[@]}"
  fi
  # **The SELinux module and the labels** (deploy/selinux.sh), once all this
  # run places stands: a program placed anew takes its folder's label until it
  # is given its own. A rollback leaves the new module loaded, since its
  # domains block nothing, and labels what it put back (restore).
  load_selinux_module "$BUILT/$SELINUX_MODULE.pp" "$(tuple_selinux_policy)" || rollback "the SELinux module could not be loaded, or a folder not labelled"
  printf '  %s\n' "$(selinux_plan)"
  if [ "$LDSO_WRITE" -eq 1 ] || [ $(( ${#LIB_CHANGED[@]} + ${#LIB_LINKS[@]} + ${#LIB_STALE[@]} )) -gt 0 ]; then
    sudo ldconfig
    printf '  ran ldconfig\n'
  fi
  # **The SPU resolves its engine from the library directory**, as admin's
  # start step will run it (deploy/engine-libraries.sh): ldd's status, no
  # library not found, and every engine library a file in $LIB_DIR, whatever
  # loader variables the operator's shell carries. Read whole, then
  # searched, never through a consumer that stops early under `pipefail`.
  rc=0
  LDD_SAID=$(spu_ldd "$BIN_DIR/weaver-spu" "$LIB_DIR") || rc=$?
  if [ "$rc" -ne 0 ]; then
    printf '%s\n' "$LDD_SAID" >&2
    rollback "ldd could not read the installed weaver-spu (it exited $rc)"
  fi
  if ! UNRESOLVED=$(engine_resolved "$LDD_SAID" "$LIB_DIR"); then
    printf '%s\n' "$UNRESOLVED" >&2
    rollback "weaver-spu has unresolved libraries after the install, or resolves its engine outside $LIB_DIR"
  fi
  printf '  weaver-spu resolves every library it names, %s of them the engine'"'"'s from %s\n' \
    "$(grep -cE '^[[:space:]]*lib(ggml|llama)' <<<"$LDD_SAID" || true)" "$LIB_DIR"
  printf '  previous binaries and libraries kept at %s\n' "$BACKUP"
else
  say "install"
  # The module alone may be new: what stands of it is not compared.
  load_selinux_module "$BUILT/$SELINUX_MODULE.pp" "$(tuple_selinux_policy)" || rollback "the SELinux module could not be loaded, or a folder not labelled"
  printf '  %s\n' "$(selinux_plan)"
  printf '  nothing else to install; continuing to reconcile and verify\n'
fi

# **Admin's answer on stdout and its cause on stderr, both kept.** Admin
# prints its answer as the last line on stdout and writes why it refused to
# stderr before it, as `boundary unverified: <cause>` or `config invalid:
# <cause>`. The answer is what a caller compares. The cause is what the
# operator reads beside a rollback, and a `tail -1` over the merged stream
# kept the one and dropped the other, so a refusal named no reason (#673,
# measured on the W4a run of 2026-09-25). Every line before the answer is
# relayed to stderr, marked as admin's.
# **A refusal is this function's answer, not its failure.** `weaver-admin`
# exits non-zero when it refuses, and under `set -e` a bare substitution
# would kill the script at the first agent that needed reconciling, which is
# every agent step 8 exists for. Measured on this box 2026-09-04: the run
# printed the step's header, installed binaries already in place, and
# stopped without reconciling, verifying, or rolling back.
admin_answer() {
  local said
  # **A load needs no scope of its own** (weaver-admin-Spec 6.1): admin's
  # start step asks PID1 for the agent's own scope and moves itself into it,
  # so a load from this script stands as one from any other invoker.
  said=$(sudo -n WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$BIN_DIR/weaver-admin" "$1" "$2" 2>&1) || true
  [ -n "$said" ] || return 0
  printf '%s\n' "$said" | sed '$d' | sed 's/^/  admin: /' >&2
  printf '%s\n' "$said" | sed -n '$p'
}

validate() {
  admin_answer validate "$1"
}

# **schema_rejudged AGENT DECL: the laid schema judged by this build alone**
# (the planning seat's review of #795): admin judges the loop before the
# schema, so an agent with no loop answers `loop` whatever its schema's
# state. Where its declaration names a schema, the same lay is asked again:
# the frame is the laid file's bytes under the declaration's three members,
# admin's lay parses them with this build's grammar, and with the key
# standing it can only answer laid `again`, writing nothing, or refuse
# (weaver-admin-Spec section 4, the schema laid, step 4). Prints admin's
# answer, and answers 0 only for laid again with the declared digest.
schema_rejudged() {
  local said
  said=$(python3 -I -c '
import hashlib, json, sys, tomllib
key = tomllib.load(open(sys.argv[1], "rb"))["state-schema"]
body = open(sys.argv[2], "rb").read()
head = {"length": len(body), "sha256": key["sha256"], "form": "schema",
        "version": key["version"], "origin": key["origin"]}
sys.stdout.buffer.write((json.dumps(head, separators=(",", ":")) + "\n").encode() + body)
  ' "$2" "$(dirname -- "$2")/schema.toml" \
    | sudo -n WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$BIN_DIR/weaver-admin" lay-schema "$1" 2>&1 | tail -n 1) || true
  printf '%s\n' "${said:-no answer}"
  python3 -I -c '
import json, sys, tomllib
try:
    said = json.loads(sys.argv[1])
    want = tomllib.load(open(sys.argv[2], "rb"))["state-schema"]["sha256"]
except (ValueError, OSError, KeyError, TypeError):
    sys.exit(1)
sys.exit(0 if isinstance(said, dict) and said.get("kind") == "schema_laid"
         and said.get("again") is True and said.get("sha256") == want else 1)
  ' "$said" "$2"
}

# -------------------------------------------------------- 8. reconcile agents
# **The stack record names the shell** (#29, weaver-admin-Spec section 9): a
# box bootstrapped before it gains `shell-binary`, which create-agent.sh copies
# into each new agent's root. An agent made before it carries none, and a
# declaration of it electing `sh` refuses at validate until it is recreated.
# A rollback removes the key this run wrote, as it removes the busybox it
# added, so a rolled-back record never names a file the rollback took away.
if [ ! -e "$STACK/shell-binary" ]; then
  # Set before the write, so a write, a chmod or a signal that ends the run
  # part way leaves restore() removing a key this run may have written.
  SHELL_KEY_WRITTEN=1
  printf '%s\n' "$BIN_DIR/busybox" | sudo tee "$STACK/shell-binary" >/dev/null
  sudo chmod 0644 "$STACK/shell-binary"
  printf '  the stack record gains shell-binary = %s\n' "$BIN_DIR/busybox"
fi
# **The stack record names shell-con** (weaver-admin-Spec section 9): a box
# bootstrapped before shell-con gains `shell-con-binary`, the member installed
# above, and `python-interpreter`, the pinned interpreter's one file under
# the record's prefix, which create-agent.sh copies into each new agent's
# root. **The two keys are written only where they agree as admin judges
# them** (review of #882): admin takes shell-con-binary at <prefix>/bin and the
# interpreter under that same prefix, so a record whose worker-binary lies
# outside <prefix>/bin, where the member was just installed, gains neither,
# and an agent electing shell-con there refuses at load, naming the keys.
# bootstrap-stack.sh and install-carry.sh lay the members in <prefix>/bin.
# A rollback removes each key this run wrote, as it removes the shell's.
for shell_con_key in shell-con-binary python-interpreter; do
  [ ! -e "$STACK/$shell_con_key" ] || continue
  if [ "$BIN_DIR" != "$PREFIX/bin" ]; then
    printf '  the stack record gains no %s: its worker-binary lies in %s, not %s/bin, so shell-con installed there has no interpreter under one prefix with it, and an agent that elects shell-con on this stack refuses at load\n' "$shell_con_key" "$BIN_DIR" "$PREFIX"
    continue
  fi
  case $shell_con_key in
    shell-con-binary) shell_con_value="$BIN_DIR/weaver-shell-con" ;;
    *) shell_con_value="$PREFIX/lib/weaver-shell-con-python/bin/python3.10" ;;
  esac
  # Named before the write, so a run that ends part way removes it.
  SHELL_CON_KEYS_WRITTEN+=("$shell_con_key")
  printf '%s\n' "$shell_con_value" | sudo tee "$STACK/$shell_con_key" >/dev/null
  sudo chmod 0644 "$STACK/$shell_con_key"
  printf '  the stack record gains %s = %s\n' "$shell_con_key" "$shell_con_value"
done
# **The connectors' two keys**: gate-con's path, which create-agent.sh copies
# into each new agent's root, and the digests of what this run laid. A run that
# rolls back puts back what each held.
connector_key() { # connector_key KEY VALUE
  local prior
  prior=$(read_key "$1")
  [ "$prior" != "$2" ] || return 0
  CONNECTOR_KEY_PRIOR[$1]=$prior
  # Named before the write, so a run that ends part way puts it back.
  CONNECTOR_KEYS_WRITTEN+=("$1")
  printf '%s\n' "$2" | sudo tee "$STACK/$1" >/dev/null
  sudo chmod 0644 "$STACK/$1"
  printf '  the stack record'"'"'s %s is written\n' "$1"
}
connector_key gate-con-binary "$CONNECTOR_BIN/gate-con"
connector_key "$CONNECTOR_RECORD" "$CONNECTOR_FILES"
connectors_adopted_said

say "reconcile declarations"
[ -n "$AGENTS" ] || printf '  no agents to reconcile\n'
# **An agent with no loop laid is reconciled and not loaded** (the operator's
# ruling of 2026-12-08: an agent is laid with none). Its validate answers
# `config_invalid` naming `loop`, and the loop's judgment runs last in admin's
# inventory (weaver-admin-Spec section 4), so every judgment before it passed.
# Step 9 names it and asks it no load, since a serving load refuses it. The
# answer is the same for an agent never given a loop and one whose loop folder
# was lost, so each is named on standard error as well.
# **An agent with no schema laid is reconciled the same way** (the planning
# seat's ruling of 2026-12-12 on C1's point 1): the schema's judgment is the
# inventory's last, after the loop's, so an agent whose validate answers
# `config_invalid` naming `state-schema` passed every other judgment, its loop
# included. It is named and asked no load, and never rolled back: an agent
# made before the declared schema is recreated under template 1
# (REDEPLOY.md), and one made with --no-schema waits on lay-schema. **Only
# where its declaration names no schema**: admin gives the same answer for a
# laid schema the new build's grammar refuses, a file whose digest is not
# the declared one, and a `[state-schema]` out of its rules, and each of
# those is a fault the update may have made, so it rolls back as any other
# refusal does. An agent with no loop is judged for its schema on its own
# (schema_rejudged), since admin's loop answer stands before the schema's.
NO_LOOP=""
NO_SCHEMA=""
for agent in $AGENTS; do
  decl=$(declaration_of "$agent") || exit 1
  if [ ! -f "$decl" ]; then
    printf '  %-12s no declaration at %s\n' "$agent" "$decl"
    continue
  fi
  move_retired_loop "$agent"
  verdict=$(validate "$agent")
  if answered_validated "$verdict"; then
    printf '  %-12s validated\n' "$agent"
    continue
  fi
  if [ "$verdict" = '{"kind":"config_invalid","field":"loop"}' ]; then
    # **Its schema is judged on its own** where its declaration names one,
    # so a laid schema this build refuses rolls back here too, and never
    # waits for the first load after install-loop (a laid schema is never
    # replaced).
    named=0
    declared_in "$decl" state-schema any >/dev/null 2>&1 || named=$?
    if [ "$named" -eq 0 ]; then
      said=$(schema_rejudged "$agent" "$decl") \
        || rollback "$agent holds no loop, and its laid schema does not judge under this build: $said"
    elif [ "$named" -ne 3 ]; then
      rollback "$agent holds no loop, and its declaration could not be read for its schema"
    fi
    printf '  %-12s no loop laid: every judgment before the loop'"'"'s passed\n' "$agent"
    printf '%s holds no loop: a serving load refuses it until a loop is installed through install-loop\n' "$agent" >&2
    NO_LOOP="$NO_LOOP $agent"
    continue
  fi
  named=0
  declared_in "$decl" state-schema any >/dev/null 2>&1 || named=$?
  if [ "$verdict" = '{"kind":"config_invalid","field":"state-schema"}' ] && [ "$named" -eq 3 ]; then
    printf '  %-12s no schema laid: every judgment before the schema'"'"'s passed\n' "$agent"
    printf '%s holds no schema: a serving load refuses it until a schema is laid through lay-schema\n' "$agent" >&2
    NO_SCHEMA="$NO_SCHEMA $agent"
    continue
  fi
  # Anything else admin refuses is the operator's to fix.
  rollback "$agent refuses and this script will not guess the fix: $verdict"
done

# **member_said AGENT: the state member's last words, beside a load that did
# not stand.** Read as the member, whose room it is, never as root: the
# member can put a link at that name, and root's read would follow it
# anywhere. Admin creates the log root:<the member's group> 0640 so the
# member can read it (#99 area 2 review, K12, admin's side in 2fbf439); a
# read the member is refused prints nothing.
member_said() {
  local AGENT=$1 said territory
  territory=$(territory_of "$AGENT") || return 0
  said=$(as_account "weaver-$AGENT-state" tail -n 3 "$territory/state/state.log" 2>/dev/null || true)
  [ -n "$said" ] && printf '  the state member last said:\n%s\n' "$said" >&2
  return 0
}

# **shown_running ANSWER: `show` names a run that stands**, read as JSON:
# a state other than unloaded, with at least one constituent named
# (weaver-admin-operator-contract section 2).
shown_running() {
  python3 -c 'import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
ok = isinstance(d, dict) and d.get("kind") == "state" and d.get("state") not in (None, "unloaded")
c = d.get("constituents") if isinstance(d, dict) else None
sys.exit(0 if ok and isinstance(c, list) and c else 1)' "$1"
}

# **The weaver-admin service runs what is installed before the verify**
# (deploy/admin-service.sh). The verify's load dials the service's intake, so
# a load asked while the service that ran before the install still runs would
# be judged against a service older than the admin it runs: one with no
# intake refuses every load DescriptorsUnusable, and the install would roll
# back on every host that ran one. Every agent is unloaded here, as the
# install window leaves it. It is not stopped for the window: the
# rules are held, so every verb asked meanwhile reads not granted, and a stop
# would end only its connections. systemd reads the units again, a service
# that runs is restarted where its binary or a unit changed, and both are
# enabled and started where their accounts stand. Under KillMode=process the
# restart ends the service's own process and signals no root program it
# started (the operator contract section 8.4); a run that stood would still end
# when its intake ended, which is why no restart comes while one stands.
# After a settle each unit started or restarted must read active, and the
# service restarted by systemd no time in it: a new binary that exits at once
# is a refused step, and the install rolls back: where the step issued its
# restart, a unit that ran before the step and that the step restarted or
# left down is restarted onto what is put back, and a unit the step started is
# stopped, the socket never where the service ran before.
say "the admin service"
if admin_systemd; then
  # What restarts: the socket where its unit changed, which restarts the
  # service with it, and the service where its binary or its unit changed.
  RESTARTS=()
  case " ${UNITS_CHANGED[*]} " in *" weaver-admin.socket "*) RESTARTS+=(weaver-admin.socket) ;; esac
  case " ${CHANGED[*]} ${UNITS_CHANGED[*]} " in
    *" weaver-admin-service "* | *" weaver-admin.service "*) RESTARTS+=(weaver-admin.service) ;;
  esac
  # **No restart while a run stands** (loaded_agents, deploy/admin-service.sh):
  # every agent was unloaded before the install and the connectors' rules are
  # held, but a root shell may have loaded one since, and the restart would end
  # its run. Asked just before the step, and refused naming each.
  if [ ${#RESTARTS[@]} -gt 0 ]; then
    standing=$(ADMIN_PROGRAM=$BIN_DIR/weaver-admin; loaded_agents "$AGENTS")
    [ -z "$standing" ] \
      || rollback "the weaver-admin service would restart, which ends every loaded run, and $standing, not unloaded: unload each, or read why its show did not answer, then rerun"
  fi
  # Set before the step, so a refusal part way restarts them on what is put back.
  [ ${#RESTARTS[@]} -eq 0 ] || SERVICE_RESTARTED=1
  enable_admin_service "${RESTARTS[@]}" \
    || rollback "systemctl refused a step for the weaver-admin service, or a unit of it is not active, named above"
  # **A connector that runs, runs what is installed.** One that does not run is
  # left as it is.
  if [ ${#CONNECTOR_LAY[@]} -gt 0 ]; then
    CONNECTORS_RESTARTED=1
    restart_connectors || rollback "systemctl refused to restart the connectors that run, or one of them does not stay up, named above"
    printf '  restarted the connectors where they ran\n'
  fi
else
  printf '  systemd does not manage this box: nothing enabled or restarted\n'
fi

# -------------------------------------------------------------------- 9. verify
# A load that is not read back is an install that was not verified. **The
# load is judged by admin's own answer** (the operator's ruling of
# 2026-12-19): the record streams to the weaver-admin service and on to
# Weaver Web, out of this script's reach, so the load must answer the idle
# state and `show` must then name the run and its constituents.
# **Every agent root under the base, not the first one.** Step 8 reconciles
# each of them, so verifying one and reporting the box current would leave
# the others' declarations changed and never loaded.
say "verify"
VERIFIED=0
[ -n "$AGENTS" ] || printf '  no agents to verify\n'
for AGENT in $AGENTS; do
  decl=$(declaration_of "$AGENT") || exit 1
  if [ ! -f "$decl" ]; then
    printf '  %-12s no declaration, not verified\n' "$AGENT"
    continue
  fi
  case " $NO_LOOP " in
    *" $AGENT "*)
      printf '  %-12s no loop laid, not verified: a serving load refuses it until its first loop is installed\n' "$AGENT"
      continue ;;
  esac
  case " $NO_SCHEMA " in
    *" $AGENT "*)
      printf '  %-12s no schema laid, not verified: a serving load refuses it until its schema is laid\n' "$AGENT"
      continue ;;
  esac
  printf '  %s\n' "$AGENT"
  unload_verified "$AGENT" || rollback "$AGENT: the unload before the verify load did not answer unloaded, so its load would not be this install's"
  # The number is set before the load, whose unload would else remove the
  # save points past the newest ten.
  keep=$(keeps_to_set "$AGENT") || exit 1
  if [ -n "$keep" ]; then
    kept=$(printf '{"keep":%s}\n' "$keep" | admin_answer keep-save-points "$AGENT")
    case "$kept" in
      *'"kind":"save_points_kept"'*) printf '  %-12s keeps its newest %s save points, so the verify removes none\n' "$AGENT" "$keep" ;;
      *) rollback "$AGENT: keep-save-points answered ${kept:-nothing}, so the verify's unload would remove save points nobody could mark" ;;
    esac
  fi
  # Claimed before the load rather than after it, so a load that comes up and
  # then dies on its read-back is still a load the restore knows to undo.
  LOADED_AGENT="$AGENT"
  # **The load's answer is read, and only the idle state is a load** (#99
  # area 2 review, N5): a load admin rolls back after the harness authored
  # `load` (`no_residency` past the load bound, an enter that refuses, a
  # marker that does not open) answers a refusal and frees the run lock.
  verdict=$(admin_answer load "$AGENT")
  if ! answered_state "$verdict" idle; then
    member_said "$AGENT"
    rollback "$AGENT: the verify load answered ${verdict:-nothing}, not the idle state, so no load under this install stood"
  fi
  shown=$(admin_answer show "$AGENT")
  if ! shown_running "$shown"; then
    member_said "$AGENT"
    rollback "$AGENT: show after the verify load answered ${shown:-nothing}, not a run with its constituents named"
  fi
  printf '  %-12s loaded: %s\n' "$AGENT" "$shown"
  unload_verified "$AGENT" || rollback "$AGENT: the verify load's unload did not answer unloaded"
  LOADED_AGENT=""
  VERIFIED=$((VERIFIED + 1))
done
# **No agent is not a failed verify** (#39): with no root under the base there
# is nothing to load, and the install stands on the test and the build alone.
# Agents that stand and none of which verified still roll back.
# **Where every agent holds no loop or no schema, no load can verify the
# install**, as on a box with no agent (#39), and the install stands, saying
# so: a box made fresh, its agents waiting on their first loop or their
# schema, takes an update. An agent with no declaration still leaves the
# install unverified.
WAITING="${NO_LOOP}${NO_SCHEMA}"
if [ -n "$AGENTS" ] && [ "$VERIFIED" -eq 0 ] && [ "$(wc -w <<<"$WAITING")" -eq "$(wc -w <<<"$AGENTS")" ]; then
  printf '  no agent holds both a loop and a schema (%s), so no load verified this install, as on a box with no agent\n' "${WAITING# }"
else
  [ -z "$AGENTS" ] || [ "$VERIFIED" -gt 0 ] || rollback "no agent root under $ADMIN_BASE could be verified"
fi


# The verified install stands, so the held rules come back; every agent is
# left unloaded, as the verify leaves it.
say "the connector rules, put back"
[ ${#HELD_RULES[@]} -gt 0 ] || printf '  none was held\n'
COMPLETED=1
restore_rules || die "the install stands verified, but a connector rule named above did not come back: put it back by hand"
# **The install tuple, read from what is installed** (deploy/install-tuple.sh):
# the members and libraries by their installed digests, the engine as the
# lock pins it, and the CUDA runtime files the installed SPU resolves, by
# digest; no driver and no card. It replaces the previous run's record whole,
# an earlier form's included.
say "tuple"
TUPLE=$(install_tuple "$REPO" "$COMMIT" "$BIN_DIR" "$LIB_DIR" "$FEATURES" "$MEMBERS $SHELL_FILES" "${LIB_NAMES[*]}" "$LOOP_DIR" "$CONNECTOR_BIN")
printf '%s\n' "$TUPLE" | sed 's/^/  /'
printf '%s\n' "$TUPLE" | sudo tee "$STACK/install-tuple" >/dev/null
sudo chmod 0644 "$STACK/install-tuple"
printf '  written to %s\n' "$STACK/install-tuple"
say "the box is at $AFTER"
