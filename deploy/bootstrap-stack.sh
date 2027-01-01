#!/usr/bin/env bash
# Install the agent stack on a box that holds none: build at the lock, test,
# install the members and their libraries, and write the stack record.
#
#   deploy/bootstrap-stack.sh              plan: preflight, test, build; installs nothing, no sudo
#   deploy/bootstrap-stack.sh --install    then install under sudo
#   --models-root <path>                   the models root, written to the stack record
#                                          as models-root (default /mnt/weaver/models)
#   deploy/bootstrap-stack.sh --carry DIR  preflight, test, build; write a carry set to DIR, no sudo
#
# An option that takes a value is given once: a second one is refused before
# anything is read or made, naming both values. `--install` may repeat.
#
# **A carry set is the stack built here to install on another box**
# (weaver-admin-PRD section 7.2): `--carry DIR` tests and builds as the plan
# does, then writes into DIR, which must not stand yet, the members, the
# shell, the engine libraries, the CUDA runtime files the built SPU resolves
# from the toolkit whose nvcc built it, the deploy copy
# (deploy/deployed-copy.txt), the two connectors, the unit templates of the
# weaver-admin service and of the connectors, the
# loop runner's two files without the grant, which the run box computes,
# the build's half of the install tuple
# (`build-tuple`, deploy/install-tuple.sh) and a manifest
# (deploy/carry_set.py). Its last line is the manifest's sha256, which names
# the set. It installs nothing, here or anywhere, and reads nothing of this
# box's stack, so a build box that runs an agent writes one beside it. It
# refuses a tree that is not a clean git checkout, since a set names one
# commit. **A build box needs no card where CUDA_COMPUTE_CAP is set**: the
# engine's kernel build compiles for a fixed list of architectures, candle's
# for the one CUDA_COMPUTE_CAP names, and, where it is unset, for the card's
# own (#636), so a box with neither stops at the build.
# The driver's own library, which a box with no driver lacks, is the run
# box's and never carried. The operator names the toolkit by the nvcc on PATH
# and its host compiler by NVCC_CCBIN, as for any build.
#
# **This is the first install; `update-stack.sh` is every later one.** That
# script diffs the built members and engine libraries against the installed
# ones and reads every path out of the stack record, so on a box with neither
# it has nothing to read and refuses. This one writes both from the facts below and then hands
# over: after it, `create-agent.sh` makes each agent and `update-stack.sh`
# carries the box forward. It refuses to run where a stack record already
# stands, because two writers of one record is how a box drifts.
#
# **The stack record is the scripts' and admin never reads it.** Admin reads
# one agent's root, `<admin base>/<agent>/`, and nothing shared. The record at
# `/etc/weaver/stack/` holds the box-wide defaults, one file per key, which
# `create-agent.sh` copies into each new agent's root: `worker-binary`,
# `spu-binary`, `gate-binary`, `shell-binary`, `coordination-root` and `library-path`, and for
# the scripts alone `prefix`, `agent-directory` and `install-tuple`, the
# box-side half of the deployment tuple (deploy/install-tuple.sh), which
# update-stack.sh rewrites after each verified install. `headroom-bytes` and
# `load-bound-seconds` are optional, and this script writes neither.
# `models-root` is optional, written from `--models-root`, and create-agent.sh
# writes `/mnt/weaver/models` into each root where the record names none. An
# operator who writes one into the record has it copied into every agent made
# after. The admin base is created empty here, root-owned 0755, and gains one
# root per agent. **No init system is involved**: admin's start step stands
# the agent itself, on the operator's ruling of 2026-10-03 (#50), so no unit,
# run tool or control tool is installed or recorded, and each agent's
# operations log lives in its territory rather than under a box log
# directory.
#
# Box facts are environment, defaulted, printed, and never discovered from a
# directory listing (the install set is named, per update-stack.sh):
#
#   WEAVER_PREFIX        /opt/weaver            bin/ lib/ models/
#   WEAVER_ADMIN_CONFIG  /etc/weaver/admin      the admin base: one root per agent
#   WEAVER_STACK_RECORD  /etc/weaver/stack      the scripts' record of this install
#   WEAVER_OPERATOR      $SUDO_USER or $USER    named in the plan; owns nothing this makes
#   WEAVER_AGENT_DIR     /var/lib/weaver-agent  the base of each agent's folder (#578)
#   CUDA_LIB_DIR         the toolkit's lib      joins the ld.so.conf.d entry; held closed by root;
#                                               unset, the toolkit's lib for this host's target
#   NVCC_CCBIN           /usr/bin/g++-15        the host compiler nvcc builds the engine's kernels
#                                               with, a path or a name on PATH; refused before the
#                                               build unless an executable file
#   WEAVER_SELINUX_DEVEL /usr/share/selinux/devel  the macros the SELinux module is built
#                                               with (deploy/selinux.sh)
#   CARGO_TARGET_DIR     honoured; give the install its own, never a gate's
#
# The feature set and the member list are update-stack.sh's, stated again
# here rather than sourced, since that script runs its argument checks at the
# top level and cannot be sourced for its constants alone. Keep the two equal.
set -euo pipefail

say()  { printf '\n== %s\n' "$*"; }
plan() { printf '   %s\n' "$*"; }
die()  { printf '\nREFUSED: %s\n' "$*" >&2; exit 1; }

# The directory the operator ran from, which a relative --carry DIR names.
CALLER=$PWD
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO"
source "$REPO/deploy/retired-python.sh"
source "$REPO/deploy/engine-libraries.sh"
source "$REPO/deploy/install-tuple.sh"
source "$REPO/deploy/loop-grant.sh"
source "$REPO/deploy/admin-service.sh"
source "$REPO/deploy/connectors.sh"
source "$REPO/deploy/selinux.sh"

# The operator's cargo, rustup and PATH do the building; root has none of
# them. Measured 2026-09-30: under sudo the toolchain read empty and nvcc
# read none on a box that has both. sudo is asked for at the install step.
[ "$(id -u)" -ne 0 ] || die "run as the operator, not under sudo; the install step asks for sudo itself"

INSTALL=0
# **--models-root PATH: the models root `check-model` reads beneath**,
# written to the stack record as `models-root`, which create-agent.sh copies
# into each new agent's root, and where it is not given create-agent.sh writes
# /mnt/weaver/models (weaver-admin-Spec section 9).
MODELS_ROOT=""
MODELS_ROOT_GIVEN=0
CARRY=""
CARRY_GIVEN=0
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
          || die "$1 is given twice, ${GIVEN[$1]@Q} and then ${2@Q}, and neither is taken: give it once (a list is one value, comma-separated)"
        GIVEN[$1]=$2
      fi ;;
  esac
  case $1 in
    --install) INSTALL=1; shift ;;
    --models-root) [ $# -ge 2 ] || die "--models-root takes the path of the models root"; MODELS_ROOT=$2; MODELS_ROOT_GIVEN=1; shift 2 ;;
    --carry)
      [ $# -ge 2 ] && [ -n "$2" ] || die "--carry takes one argument, the directory the carry set is written to"
      CARRY=$2
      CARRY_GIVEN=1
      shift 2 ;;
    *) die "unknown argument $1" ;;
  esac
done
# **--carry stands alone**: a carry set installs nothing on this box.
if [ "$CARRY_GIVEN" = 1 ] && { [ "$INSTALL" = 1 ] || [ "$MODELS_ROOT_GIVEN" = 1 ]; }; then
  die "--carry takes one argument, the directory the carry set is written to, and no other option"
fi

# **The path as the set will stand**, every link above it followed, so the plan
# names where the set is written. Looked up only once every argument is judged.
if [ "$CARRY_GIVEN" = 1 ]; then
  [[ "$CARRY" == /* ]] || CARRY=$CALLER/$CARRY
  CARRY=$(realpath -m -- "$CARRY")
fi

PREFIX=${WEAVER_PREFIX:-/opt/weaver}
ADMIN_BASE=${WEAVER_ADMIN_CONFIG:-/etc/weaver/admin}
STACK=${WEAVER_STACK_RECORD:-/etc/weaver/stack}
OPERATOR=${WEAVER_OPERATOR:-${SUDO_USER:-$USER}}
AGENT_DIR=${WEAVER_AGENT_DIR:-/var/lib/weaver-agent}
if [ "$MODELS_ROOT_GIVEN" = 1 ]; then
  refusal=$(models_root_refusal "$MODELS_ROOT" "$ADMIN_BASE" "$AGENT_DIR")
  [ -z "$refusal" ] || die "--models-root: $refusal"
fi

# A carry set touches no prefix on this box.
# **One of the system's own directories is no prefix** (#162,
# admin-service.sh): decommission.sh would refuse to take it down.
[ -n "$CARRY" ] || ! system_dir "$PREFIX" \
  || die "the prefix $PREFIX is one of the system's own directories: choose a directory below one, such as /opt/weaver"
[ -n "$CARRY" ] || refuse_python_install "$PREFIX" "$PREFIX/bin"
# **The service's unit names the bin folder unquoted** (deploy/admin-service.sh),
# so a prefix holding a space, a backslash or a percent sign would lay an
# ExecStart= systemd splits or expands. Refused before anything is planned.
admin_bin_dir_plain "$PREFIX/bin" \
  || die "the prefix $PREFIX holds a character outside [A-Za-z0-9/._-], which the weaver-admin service's unit cannot name in ExecStart= unquoted: choose a plain prefix"

MEMBERS="worker weaver-admin weaver-gate weaver-spu weaver-state weaver-loop-launch weaver-admin-service weaver-shell-con"
# **The loop runner's folder and its grant** (weaver-coordinator-Spec section 2.5,
# deploy/loop-grant.sh): the runner and the board from loop-runner/, and the
# grant computed here, as the operator, from the interpreter that stands.
LOOP_PYTHON=${WEAVER_LOOP_PYTHON:-/usr/bin/python3}
loop_paths "$PREFIX"
# The agent's shell (#29): the static busybox and its applet list, installed
# beside the members, as update-stack.sh names them.
SHELL_FILES="busybox busybox.applets"
MEMBER_FEATURES=weaver-state/sqlite
SPU_FEATURES=weaver-spu/cuda
FEATURES="$SPU_FEATURES,$MEMBER_FEATURES"
# The engine's shared objects, the crate that builds them, the loader's
# entry and the CUDA directory it names are deploy/engine-libraries.sh's,
# which update-stack.sh sources as well.

# ---------------------------------------------------------------- 1. box facts
say "box"
plan "host          $(uname -n)"
plan "operator      $OPERATOR"
if [ -n "$CARRY" ]; then
  plan "carry set     $CARRY"
else
  plan "prefix        $PREFIX"
  plan "admin base    $ADMIN_BASE"
  plan "stack record  $STACK"
  plan "agent dir     $AGENT_DIR"
fi
plan "toolchain     $(rustup show active-toolchain 2>/dev/null | cut -d' ' -f1)"
# **The whole answer is read, then the first line that is an answer kept**
# (#39): under `pipefail`, a `head` that closed the pipe on a box with more
# than one card failed it, and an `|| echo none` inside the substitution
# printed a stray `none` line. Only a `<name>, <version>` line counts: on a
# box with no card, as an image is built, nvidia-smi prints a failure
# sentence, which is no driver, and a card in error prints its own line
# beside the healthy cards' answers.
DRIVER=$(nvidia-smi --query-gpu=name,driver_version --format=csv,noheader 2>/dev/null || true); DRIVER=$(grep -E ', [0-9]+(\.[0-9]+)+$' <<<"$DRIVER" || true); DRIVER=${DRIVER%%$'\n'*}
plan "driver        ${DRIVER:-none}"
plan "nvcc          $(nvcc --version 2>/dev/null | tail -1 | sed 's/^Build //' || echo none)"
plan "will build    $FEATURES"
# The line names all three things this script installs: the members, the
# shell and the engine libraries. It named the members alone.
if [ -n "$CARRY" ]; then
  plan "will carry    $MEMBERS, the connectors ($CONNECTOR_PROGRAMS), the shell ($SHELL_FILES), the engine libraries ($LIB_GLOBS) built by $ENGINE_CRATE, the CUDA runtime files ($TUPLE_RUNTIME), the deploy copy, the weaver-admin service's unit templates ($ADMIN_UNITS), the connectors' ($CONNECTOR_UNITS), the SELinux module ($SELINUX_MODULE) and the loop runner ($LOOP_FILES, its grant computed by the run box's install)"
else
  plan "will install  $MEMBERS, the connectors ($CONNECTOR_PROGRAMS, in $CONNECTOR_BIN), the shell ($SHELL_FILES), the loop runner ($LOOP_FILES grant, in $LOOP_DIR, and its pycache folder), the weaver-admin service's units ($ADMIN_UNITS, in $ADMIN_UNIT_DIR), the connectors' ($CONNECTOR_UNITS), and the engine libraries ($LIB_GLOBS) built by $ENGINE_CRATE"
fi

command -v nvcc >/dev/null || die "no nvcc on PATH and the build carries $SPU_FEATURES"
SELINUX_REFUSAL=$(selinux_build_refusal)
[ -z "$SELINUX_REFUSAL" ] || die "$SELINUX_REFUSAL"
# A build that is carried loads nothing here.
[ -n "$CARRY" ] || SELINUX_REFUSAL=$(selinux_tools_refusal)
[ -z "$SELINUX_REFUSAL" ] || die "$SELINUX_REFUSAL"
# **The cccl window is read from the header nvcc reads, by no package
# manager, and a version that cannot be read refuses** (deploy/install-tuple.sh,
# `cccl_read`): on a box without pacman the check once skipped itself.
cccl_read || die "the CCCL version nvcc reads cannot be read: $CCCL_WHY. The build's CCCL window is unchecked, so nothing is built"
plan "cccl          $CCCL_READ ($CCCL_HEADER)"
cccl_in_window "$CCCL_READ" || die "cccl $CCCL_READ is outside the 3.1.4-3.3.4 window #397 measured. Fix the pin first."
# **The host compiler is an executable file before the long build**
# (deploy/engine-libraries.sh, `host_compiler`).
host_compiler
plan "ccbin         $NVCC_CCBIN"
# **The shell's build needs its tools before the long build, not after** (#29).
"$REPO/deploy/build-busybox.sh" --preflight || exit 1
# **What stands is asked, and a question this script cannot answer refuses.**
# A path behind a directory the operator cannot traverse reads absent to `-e`,
# and a base the operator cannot list reads empty, and either would let an
# install go over a stack it never saw. `standing` answers stands or absent, or
# refuses where the look itself fails for any other reason.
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

# **creatable_in DIR: where a root step may make a new name.** DIR must be
# held closed, and also writable by no group or other even when sticky: the
# sticky bit keeps another principal from renaming an entry it does not own,
# but not from claiming a name that does not exist yet, which a later root
# `install -d` or `tee` would then follow (Codex on #45). Fails printing DIR.
creatable_in() {
  local bad mode
  bad=$(held_closed "$1") || { printf '%s' "$bad"; return 1; }
  read -r _ mode < <(stat -c '%u %a' -- "$(realpath -e -- "$1")" 2>/dev/null) || { printf '%s' "$1"; return 1; }
  (( 8#$mode & 8#022 )) && { printf '%s' "$1"; return 1; }
  return 0
}

standing() { # standing PATH: 0 stands, 1 absent, refuses where it cannot tell
  local err
  if err=$(LC_ALL=C stat -- "$1" 2>&1 >/dev/null); then return 0; fi
  case "$err" in *"No such file or directory"*) return 1 ;; esac
  die "cannot tell whether $1 stands: $err"
}
# **A carry set is written whole into a directory that does not stand, under
# one only the operator can write**, so no other principal can change a file
# between its digest and the manifest, and a set is never written over
# another. Every directory above that one is owned by the operator or root
# and writable by no group or other unless sticky, so no other principal can
# rename it away mid-fill. (This is wider than `held_closed`, which takes
# root's directories alone: the set is the operator's, written as the
# operator.) The
# runtime files it carries are the toolkit's own, the toolkit whose nvcc
# builds the kernels: an operator's CUDA_LIB_DIR naming another directory
# refuses rather than being silently passed over.
carry_checks() {
  local owner mode at me
  if standing "$CARRY"; then
    die "$CARRY already stands. A carry set is written whole into a directory that does not stand yet: name a new one"
  fi
  me=$(id -u)
  standing "$(dirname -- "$CARRY")" \
    || die "$(dirname -- "$CARRY"), where the carry set would be written, does not stand"
  CARRY_PARENT=$(realpath -e -- "$(dirname -- "$CARRY")" 2>&1) \
    || die "cannot resolve $(dirname -- "$CARRY"), where the carry set would be written: $CARRY_PARENT"
  CARRY=$CARRY_PARENT/$(basename -- "$CARRY")
  read -r owner mode < <(stat -L -c '%u %a' -- "$CARRY_PARENT" 2>/dev/null) \
    || die "cannot read $CARRY_PARENT, where the carry set would be written"
  { [ -d "$CARRY_PARENT" ] && [ "$owner" = "$me" ] && ! (( 8#$mode & 8#022 )); } \
    || die "$CARRY_PARENT is not a directory the operator owns that no group or other can write, so another principal could change the carry set while it is written"
  at=$CARRY_PARENT
  while [ "$at" != / ]; do
    at=$(dirname -- "$at")
    read -r owner mode < <(stat -L -c '%u %a' -- "$at" 2>/dev/null) || die "cannot read $at, above where the carry set would be written"
    if { [ "$owner" != 0 ] && [ "$owner" != "$me" ]; } || { (( 8#$mode & 8#022 )) && ! (( 8#$mode & 8#1000 )); }; then
      die "$at, above where the carry set would be written, is a directory another principal could rename a name in, so the set could be swapped while it is written"
    fi
  done
  toolkit_lib_dir || die "$TOOLKIT_WHY, so the CUDA runtime files a carry set carries cannot be read"
  if [ -n "${CUDA_LIB_DIR:-}" ] &&
    [ "$(realpath -e -- "$CUDA_LIB_DIR" 2>/dev/null)" != "$(realpath -e -- "$TOOLKIT_LIB")" ]; then
    die "CUDA_LIB_DIR names $CUDA_LIB_DIR, but a carry set carries the runtime files of the toolkit whose nvcc builds the kernels, from $TOOLKIT_LIB: unset CUDA_LIB_DIR"
  fi
  [[ "$TOOLKIT_LIB" != *:* ]] || die "the toolkit's library directory $TOOLKIT_LIB holds a colon, so no library path can name it"
  plan "toolkit lib   $TOOLKIT_LIB"
}
if [ -n "$CARRY" ]; then
  carry_checks
else
  if standing "$STACK"; then
    die "$STACK already stands. This is the first install; use update-stack.sh, or decommission.sh first."
  fi
  # An admin base that holds anything is a stack this script did not write: an
  # agent's root, or the box-wide configuration of the layout before 2026-10-01,
  # which is taken down, never migrated. An empty one is harmless and kept, and one
  # that cannot be listed is never read as empty.
  if standing "$ADMIN_BASE"; then
    listing=$(LC_ALL=C ls -A -- "$ADMIN_BASE" 2>&1) || die "cannot list $ADMIN_BASE to see whether it holds configuration: $listing"
    [ -z "$listing" ] || die "$ADMIN_BASE already holds configuration. This is the first install; use update-stack.sh, or decommission.sh first."
  fi
  if standing "$PREFIX/bin"; then die "$PREFIX/bin already stands. Decommission first."; fi
  # **The base and the record are placed only where admin's rule holds**, judged
  # at the nearest directory that stands, since this script makes the rest root
  # 0755: admin refuses every verb on a root whose base or any directory above it
  # another principal could write, and verify-load.sh refuses a record that is
  # not closed (Codex on #45).
  for placed in "$ADMIN_BASE" "$STACK" "$AGENT_DIR" "$CONNECTOR_BIN"; do
    at=$placed
    while ! standing "$at"; do at=$(dirname -- "$at"); done
    # Where a component is still missing, the nearest standing directory must be
    # one no other principal can make a name in, sticky or not.
    if [ "$at" = "$placed" ]; then
      bad=$(held_closed "$at") || die "$placed is not held closed by root at $bad, so admin would refuse it"
    else
      bad=$(creatable_in "$at") || die "$placed would be made under $bad, where another principal could claim the missing name first"
    fi
  done
  # The CUDA directory joins the loader's entry beside $PREFIX/lib, so it is
  # judged as admin judges the library path (deploy/engine-libraries.sh). Unset,
  # it is the toolkit's own library directory.
  cuda_lib_dir
  plan "cuda lib dir  $CUDA_LIB_DIR"
  loader_dir CUDA_LIB_DIR "$CUDA_LIB_DIR"
fi

say "tree"
# The install tuple names the commit in full, read here and not after the
# build, since the checkout may move during it. A status that cannot be read
# refuses rather than reading as a clean tree.
if git -C "$REPO" rev-parse --short HEAD >/dev/null 2>&1; then
  REV=$(git -C "$REPO" rev-parse --short HEAD)
  COMMIT=$(git -C "$REPO" rev-parse HEAD)
  TREE_STATUS=$(git -C "$REPO" status --porcelain=v1 --untracked-files=all) \
    || die "cannot read the tree's status, so whether $REV is the tree built is unknown"
  if [ -n "$TREE_STATUS" ]; then
    [ -z "$CARRY" ] || die "the tree at $REV is not clean, and a carry set names the one commit it was built from: commit or remove what git status lists"
    REV="$REV-dirty"
    COMMIT="$COMMIT-dirty"
  fi
else
  [ -z "$CARRY" ] || die "the tree is not a git checkout, and a carry set names the one commit it was built from"
  REV="nogit-$(sha256sum Cargo.lock | cut -c1-12)"
  COMMIT=$REV
fi
[ -z "$CARRY" ] || [[ "$COMMIT" =~ ^[0-9a-f]{40}$ ]] || die "git names the commit as '$COMMIT', not 40 hex digits"
plan "revision      $REV"
BUILT=$(cargo metadata --format-version 1 --no-deps --offline --locked 2>/dev/null \
  | python3 -c 'import json,sys
try: print(json.load(sys.stdin).get("target_directory",""))
except ValueError: pass' || true)
[ -n "$BUILT" ] || die "cargo metadata names no target directory"
BUILT="$BUILT/release"
plan "built into    $BUILT"
"$REPO/process/gates/lock.sh" >/dev/null 2>&1 && plan "lock          in step" || plan "lock          lock.sh answered $? (0 in step, 1 drift, 2 unchecked)"

# ---------------------------------------------------------------- 2. test
# weaver-analysis left the workspace on 2026-09-30, so the selection is the
# three members whose tests reach the seams this install serves.
say "test"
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
  printf '   output: %s\n' "$log"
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
  printf '   %s passed, %s failed\n' "$passed" "$failed"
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

# ---------------------------------------------------------------- 3. build
say "build"
# **A build that fails refuses with its diagnostics** (#128): its status was
# discarded behind `| grep ... || true`, and the binary check below then
# passed on whatever an earlier build left in the target directory. The
# output goes to a log as the test step's does; a clean build prints its
# unused-code warnings from it as before. **The CUDA host compiler is
# update-stack.sh's default too**, the two scripts building one workspace:
# a failed build no longer passing on stale binaries, a host compiler the
# kernels refuse would otherwise stop a bootstrap the update builds.
# The build's machine messages go to BUILD_MESSAGES, a file mktemp makes,
# which `engine_out` reads for the engine's output directory
# (deploy/engine-libraries.sh); its rendered diagnostics and progress go to
# the log.
# **A commit names every byte the build ships but for one source of the engine**
# (the operator's ruling of 2026-11-15): `fattn-vec-instance-f16-f16.cu`, in
# `libggml-cuda.so`, compiles to other card code each time for the generations 120
# and 121 (measured on 2026-12-29, #981). So a set is built once and carried, and
# its list of sums names the bytes that run. nvcc names its temporaries after each object (`-objtemp`)
# rather than after its process id, whose digits otherwise land in the
# objects' symbol tables. An NVCC_APPEND_FLAGS the operator sets is kept
# after it. ggml compiles cubins only, because cicc's PTX for some of its
# kernels differs from build to build: CMAKE_CUDA_ARCHITECTURES is ggml's own
# list for this toolkit with its two PTX entries (75-virtual, 80-virtual)
# dropped, and llama-cpp-sys-2 hands every CMAKE_* variable to CMake as a
# define. **A card off that list gets no ggml device code from this build**,
# so the gguf engine does not run on it. A family is served by adding its
# -real entry, at the price of build time. Neither setting reaches an engine
# build the target directory already holds: the build script of
# llama-cpp-sys-2 reruns on neither variable.
run_build() {
  local log="${BUILT%/release}/weaver-deploy-build-$$.log" rc=0
  BUILD_MESSAGES=$(mktemp "${BUILT%/release}/weaver-deploy-messages-XXXXXX") \
    || die "no file for the build's messages could be made beside $BUILT"
  # No other exit trap stands, so a signal during the long build still
  # removes the file.
  trap 'rm -f -- "$BUILD_MESSAGES"' EXIT
  printf '   output: %s\n' "$log"
  # **The connectors' two packages are left out** (weaver-connectors-Spec section 3):
  # built in one command with them, the agent's programs would be compiled with the
  # features that the connectors ask of the libraries both use.
  NVCC_CCBIN="$NVCC_CCBIN" \
  NVCC_APPEND_FLAGS="-objtemp${NVCC_APPEND_FLAGS:+ $NVCC_APPEND_FLAGS}" \
  CMAKE_CUDA_ARCHITECTURES="86-real;89-real;120a-real;121a-real" \
    cargo build --release --locked --workspace --exclude weaver-link --exclude weaver-connectors \
      --message-format=json-render-diagnostics \
      --features "$FEATURES" >"$BUILD_MESSAGES" 2>"$log" || rc=$?
  # **Then the connectors, by a command of their own**, into the same folder.
  [ "$rc" -ne 0 ] || cargo build --release --locked -p weaver-connectors >>"$log" 2>&1 || rc=$?
  if [ "$rc" -ne 0 ]; then
    rm -f -- "$BUILD_MESSAGES"
    # The cause first, where cargo names one, then the run's end: a long
    # captured output can push the panic or the first error out of the tail.
    grep -m 12 -E -A 6 '^(error(\[|:)|failures:|---- )|panicked at' -- "$log" >&2 || true
    printf '   ...\n' >&2
    tail -n 60 -- "$log" >&2
    die "the build failed (cargo exited $rc); the whole output is kept in $log"
  fi
  grep -E '^(error|warning: unused)' -A4 -- "$log" || true
  rm -f -- "$log"
}
run_build
# **The engine's output directory is the one cargo names for this build**,
# never the newest by time (deploy/engine-libraries.sh).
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
for b in $MEMBERS $CONNECTOR_PROGRAMS; do [ -x "$BUILT/$b" ] || die "$BUILT/$b was not built"; done
# **The agent's shell, built from its pinned source and configuration** (#29,
# weaver-gate-Spec 8.1): a static busybox and its applet list, written beside
# the members and installed with them.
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
LIBS=()
LIB_NAMES=()
for g in $LIB_GLOBS; do for f in "$SYS_OUT"/$g; do [ -e "$f" ] && LIBS+=("$f"); done; done
# The versioned files, which the install tuple names by digest; the links
# carry no content of their own.
for f in "${LIBS[@]}"; do [ -L "$f" ] || LIB_NAMES+=("${f##*/}"); done
[ ${#LIBS[@]} -gt 0 ] || die "no engine libraries matched $LIB_GLOBS under $SYS_OUT"
plan "engine out    $SYS_OUT"
plan "members       $MEMBERS"
plan "libraries     $(printf '%s ' "${LIBS[@]##*/}")"

# ---------------------------------------------------------------- 4. carry
# **The carry set** (weaver-admin-PRD section 7.2), written into a directory
# made beside DIR, closed to all but the operator while it is filled, and
# renamed to DIR only once its manifest is whole, so DIR is a whole set or
# does not stand. The built SPU is read as a run box's install will read
# the carried one (deploy/engine-libraries.sh, `carry_resolved`): its
# engine from the engine's output directory, each runtime file from the
# toolkit's library directory, no library or symbol version missing but the
# driver's, and no other library of the toolkit. A file is carried under
# its own name with its mode set, 0755, or 0644 for the applet list and any
# deploy file not executable here; a link as a link.
write_carry() {
  local rc=0 ldd_said resolved staging line name file target deployed now status f
  [[ "$SYS_OUT" != *:* ]] || die "the engine's output directory $SYS_OUT holds a colon, so no library path can name it"
  ldd_said=$(spu_ldd "$BUILT/weaver-spu" "$SYS_OUT:$TOOLKIT_LIB") || rc=$?
  [ "$rc" -eq 0 ] || { printf '%s\n' "$ldd_said" >&2; die "ldd could not read the built weaver-spu (it exited $rc)"; }
  if ! resolved=$(carry_resolved "$ldd_said" "$SYS_OUT" "$TOOLKIT_TOP" "$TOOLKIT_LIB" $TUPLE_RUNTIME); then
    printf '%s\n' "$resolved" >&2
    die "the built weaver-spu does not resolve as a carry set carries it: its engine from $SYS_OUT, its CUDA runtime from $TOOLKIT_LIB and nothing else from the toolkit at $TOOLKIT_TOP"
  fi
  staging=$(mktemp -d "$CARRY_PARENT/.carry-XXXXXX") || die "no directory to fill could be made in $CARRY_PARENT"
  trap 'rm -rf -- "$staging"' EXIT
  mkdir -m 0755 -- "$staging/bin" "$staging/lib" "$staging/deploy" "$staging/units" "$staging/loop" "$staging/selinux" "$staging/connectors"
  for b in $CONNECTOR_PROGRAMS; do install -m 0755 -- "$BUILT/$b" "$staging/connectors/$b"; done
  for b in $MEMBERS busybox; do install -m 0755 -- "$BUILT/$b" "$staging/bin/$b"; done
  install -m 0644 -- "$BUILT/busybox.applets" "$staging/bin/busybox.applets"
  for f in "${LIBS[@]}"; do
    if [ -L "$f" ]; then cp -P -- "$f" "$staging/lib/${f##*/}"; else install -m 0755 -- "$f" "$staging/lib/${f##*/}"; fi
  done
  while IFS=$'\t' read -r name file; do
    install -m 0755 -- "$file" "$staging/lib/${file##*/}"
    [ "$name" = "${file##*/}" ] || ln -s -- "${file##*/}" "$staging/lib/$name"
    plan "runtime       $name -> ${file##*/}"
  done <<<"$resolved"
  deployed=$REPO/deploy/deployed-copy.txt
  while IFS= read -r line; do
    case $line in ""|"#"*) continue ;; esac
    [[ "$line" =~ ^[A-Za-z0-9._-]+$ && -f "$REPO/deploy/$line" ]] \
      || die "deploy/deployed-copy.txt names '$line', which is not a file beside it"
    if [ -x "$REPO/deploy/$line" ]; then target=0755; else target=0644; fi
    install -m "$target" -- "$REPO/deploy/$line" "$staging/deploy/$line"
  done <"$deployed"
  install -m 0644 -- "$deployed" "$staging/deploy/deployed-copy.txt"
  # **The units' templates travel in their own directory**: the
  # set's directories hold no folder, and the install renders each with the
  # run box's bin folder and lays it where systemd reads units, never under
  # the prefix (deploy/install-carry.sh).
  for unit in $ADMIN_UNITS $CONNECTOR_UNITS; do install -m 0644 -- "$REPO/deploy/units/$unit.in" "$staging/units/$unit.in"; done
  install -m 0644 -- "$BUILT/$SELINUX_MODULE.pp" "$staging/selinux/$SELINUX_MODULE.pp"
  # **The loop runner's files travel without their grant** (deploy/loop-grant.sh):
  # the grant names the interpreter and the libraries of the box that runs
  # the loop, so the run box's install computes it there.
  for f in $LOOP_FILES; do install -m 0644 -- "$REPO/loop-runner/$f" "$staging/loop/$f"; done
  build_tuple "$REPO" "$COMMIT" "$staging/bin" "$staging/lib" "$FEATURES" "$MEMBERS $SHELL_FILES" \
    "${LIB_NAMES[*]}" "$resolved" "$staging/loop" >"$staging/build-tuple"
  chmod 0644 -- "$staging/build-tuple"
  sed 's/^/   /' "$staging/build-tuple"
  # **The tree is still the commit the set names**, read again once the
  # deploy copy and the build half have been read from the checkout, which a
  # checkout or an edit during the build would move. Tracked files alone:
  # the run writes its own target and logs, which may sit in the tree
  # unignored. A checkout made and undone before this read is not seen.
  now=$(git -C "$REPO" rev-parse HEAD 2>/dev/null) || now=""
  status=$(git -C "$REPO" status --porcelain=v1 --untracked-files=no 2>/dev/null) || status="unreadable"
  { [ "$now" = "$COMMIT" ] && [ -z "$status" ]; } \
    || die "the tree moved during the build (HEAD reads '${now:-unread}', or git status lists changes), so a set written now would carry files of another commit than $COMMIT; nothing is written"
  python3 "$REPO/deploy/carry_set.py" write "$staging" "$COMMIT" || die "the carry set's manifest could not be written"
  CARRY_SHA=$(sha256sum <"$staging/MANIFEST" | cut -d' ' -f1)
  chmod 0755 -- "$staging"
  standing "$CARRY" && die "$CARRY came to stand while the set was written; the set is not written"
  # No-clobber, so a directory that came to stand since is never replaced
  # (rename(2) replaces an empty one); the filled directory still standing
  # means the rename did not happen.
  mv -T -n -- "$staging" "$CARRY" || true
  [ ! -e "$staging" ] || die "the filled set could not be renamed to $CARRY, which may have come to stand while it was written; the set is not written"
  trap - EXIT
  plan "written to $CARRY: $(wc -l <"$CARRY/MANIFEST") manifest lines"
  say "carry set written. Its manifest's sha256, which names it:"
  printf '%s\n' "$CARRY_SHA"
}
if [ -n "$CARRY" ]; then
  say "carry set"
  write_carry
  exit 0
fi

# ---------------------------------------------------------------- 5. plan
say "plan"
CONNECTOR_FILES=$(connector_files "$BUILT" "$REPO/deploy/units") || die "the connectors or their units could not be read"
connector_judge "$CONNECTOR_FILES" "" || die "$CONNECTOR_WHY"
plan "install -d $PREFIX/bin $PREFIX/lib  (root, 0755)"
for b in $MEMBERS; do plan "install $b -> $PREFIX/bin/$b  $(sha256sum < "$BUILT/$b" | cut -c1-12)"; done
plan "cp -a ${#LIBS[@]} library files and links -> $PREFIX/lib"
plan "write $LDSO_CONF = $PREFIX/lib and $CUDA_LIB_DIR, then ldconfig"
plan "install busybox -> $PREFIX/bin/busybox (root, 0755) and busybox.applets beside it (root, 0644)"
LOOP_REFUSAL=$(loop_standing_refusal)
[ -z "$LOOP_REFUSAL" ] || die "$LOOP_REFUSAL"
LOOP_REFUSAL=$(loop_placing_refusal)
[ -z "$LOOP_REFUSAL" ] || die "$LOOP_REFUSAL"
LOOP_GRANT=$(loop_grant "$LOOP_PYTHON" "$LOOP_PYCACHE") || die "the loop runner's grant could not be computed from $LOOP_PYTHON"
plan "install -d $LOOP_DIR (root:root 0755): $LOOP_FILES and grant (root:root 0644), the grant computed from $(sed -n 's/^interpreter [0-9a-f]* //p' <<<"$LOOP_GRANT")"
plan "install -d $LOOP_PYCACHE (root:root 0755), empty"
plan "write $STACK/{worker-binary,spu-binary,gate-binary,shell-binary,shell-con-binary,python-interpreter,coordination-root,library-path,prefix,agent-directory,install-tuple}  (root, 0755 / 0644)"
connector_plan "$CONNECTOR_FILES"
plan "write $STACK/gate-con-binary = $CONNECTOR_BIN/gate-con, and $STACK/$CONNECTOR_RECORD, the digests of the connectors and their units"
if [ -n "$MODELS_ROOT" ]; then
  plan "write $STACK/models-root = $MODELS_ROOT  (--models-root)"
else
  plan "no models-root written: no --models-root, so agents made now read beneath $MODELS_ROOT_DEFAULT"
fi
plan "install -d $ADMIN_BASE (root:root 0755): empty; create-agent.sh adds one root per agent"
plan "install -d $AGENT_DIR (root:root 0755): each agent's folder <name>/, root:root 0755, holding its territory weaver-<name>/ (root:weaver-<name>-state 0710, not setgid) and its home home/"
for unit in $ADMIN_UNITS; do
  # Read first, so a read that fails is a refusal naming the unit rather than
  # a blank word inside the plan's line, which set -e does not see.
  unit_state=$(admin_unit_state "$REPO/deploy/units" "$PREFIX/bin" "$unit") \
    || die "the state of $ADMIN_UNIT_DIR/$unit could not be read against deploy/units/$unit.in"
  plan "lay $ADMIN_UNIT_DIR/$unit (root:root 0644) from deploy/units/$unit.in: $unit_state"
done
if admin_systemd; then
  plan "then systemctl daemon-reload, try-restart $ADMIN_UNITS where they run, and enable and start them where weaver-admin and weaver-admincon stand, refusing unless each it reached reads active after a settle, the service restarted by systemd no time in it"
else
  plan "systemd does not manage this box: the units are laid, and nothing enables or starts them"
fi
plan "$(selinux_plan)"
[ -d "$PREFIX/models" ] && plan "$PREFIX/models stands: $(ls "$PREFIX/models" | wc -l) entries" || plan "$PREFIX/models is absent: copy the artifacts before declaring an agent"
[ "$INSTALL" -eq 1 ] || { say "plan only. rerun with --install"; exit 0; }

# ---------------------------------------------------------------- 6. install
say "install"
# **The credential is taken without a password where sudo grants one** (the
# clone proof, 2026-12-01): an account holding NOPASSWD beside a password
# rule is asked a password by `sudo -v` while every `sudo -n <command>` runs,
# so `sudo -n true` is tried first.
{ sudo -n true 2>/dev/null || sudo -v; } || die "--install needs sudo"
sudo install -d -o root -g root -m 0755 "$PREFIX/bin" "$PREFIX/lib"
for b in $MEMBERS; do
  sudo install -o root -g root -m 0755 "$BUILT/$b" "$PREFIX/bin/$b"
  plan "installed $b"
done
sudo install -o root -g root -m 0755 "$BUILT/busybox" "$PREFIX/bin/busybox"
sudo install -o root -g root -m 0644 "$BUILT/busybox.applets" "$PREFIX/bin/busybox.applets"
plan "installed busybox and busybox.applets"
lay_loop "$REPO/loop-runner" "$LOOP_GRANT"
plan "laid $LOOP_DIR ($LOOP_FILES grant) and $LOOP_PYCACHE"
# Each placed by `install_library` (deploy/engine-libraries.sh), root's from
# the moment it has a name.
for f in "${LIBS[@]}"; do install_library "$f" "$PREFIX/lib/${f##*/}"; done
plan "installed ${#LIBS[@]} library files and links"
printf '%s\n%s\n' "$PREFIX/lib" "$CUDA_LIB_DIR" | sudo tee "$LDSO_CONF" >/dev/null
sudo chmod 0644 "$LDSO_CONF"
sudo ldconfig
plan "wrote $LDSO_CONF ($PREFIX/lib, $CUDA_LIB_DIR) and ran ldconfig"
# **The SPU resolves its engine from the library directory**, as admin's
# start step will run it (deploy/engine-libraries.sh): ldd's status, no
# library not found, and every engine library a file in $PREFIX/lib. Read
# whole, then searched: `ldd | grep -q` under `pipefail` answered false where
# grep's early exit killed ldd, passing an unresolved library.
rc=0
LDD_SAID=$(spu_ldd "$PREFIX/bin/weaver-spu" "$PREFIX/lib") || rc=$?
[ "$rc" -eq 0 ] || { printf '%s\n' "$LDD_SAID" >&2; die "ldd could not read the installed weaver-spu (it exited $rc)"; }
if ! UNRESOLVED=$(engine_resolved "$LDD_SAID" "$PREFIX/lib"); then
  printf '%s\n' "$UNRESOLVED" >&2
  die "weaver-spu has unresolved libraries after ldconfig, or resolves its engine outside $PREFIX/lib"
fi
plan "weaver-spu resolves: $(grep -cE '^[[:space:]]*lib(ggml|llama)' <<<"$LDD_SAID" || true) engine objects from $PREFIX/lib"

say "stack record"
sudo install -d -o root -g root -m 0755 "$STACK"
# Each key is made 0644 whatever the umask: create-agent.sh and update-stack.sh
# read the record without privilege (Codex on #45).
w() { printf '%s\n' "$2" | sudo tee "$STACK/$1" >/dev/null; sudo chmod 0644 "$STACK/$1"; plan "$1 = $2"; }
w worker-binary "$PREFIX/bin/worker"
w spu-binary "$PREFIX/bin/weaver-spu"
w gate-binary "$PREFIX/bin/weaver-gate"
w shell-binary "$PREFIX/bin/busybox"
# **shell-con's two keys** (weaver-admin-Spec section 9): its binary, a
# member, and the pinned interpreter's one file, whose tree is laid apart
# from this script. Admin requires both only where an agent's tool-set elects
# run_python or write_file, and judges the interpreter there.
w shell-con-binary "$PREFIX/bin/weaver-shell-con"
w python-interpreter "$PREFIX/lib/weaver-shell-con-python/bin/python3.10"
w coordination-root /run
w library-path "$PREFIX/lib"
w prefix "$PREFIX"
w agent-directory "$AGENT_DIR"
w gate-con-binary "$CONNECTOR_BIN/gate-con"
printf '%s\n' "$CONNECTOR_FILES" | sudo tee "$STACK/$CONNECTOR_RECORD" >/dev/null
sudo chmod 0644 "$STACK/$CONNECTOR_RECORD"
plan "$CONNECTOR_RECORD: ${CONNECTOR_BIN} and $ADMIN_UNIT_DIR, $(wc -l <<<"$CONNECTOR_FILES") files by digest"
connectors_adopted_said
# **The connectors, once the record names them**: a run that ends part way
# leaves no file of ours that decommission.sh does not know.
for p in "${CONNECTOR_LAY[@]}"; do
  [ "${p%/*}" = "$CONNECTOR_BIN" ] || continue
  lay_connectors "$BUILT" "$REPO/deploy/units" "$p" || die "$p could not be laid"
  plan "installed $p"
done
connectors_stand "$CONNECTOR_FILES" "$CONNECTOR_BIN" || die "a connector is not the one this run built (named above)"
[ -z "$MODELS_ROOT" ] || w models-root "$MODELS_ROOT"
sudo install -d -o root -g root -m 0755 "$ADMIN_BASE"
plan "admin base $ADMIN_BASE (empty)"
# The territories' base is root's, so no other principal can make a name in it
# and each territory is reached by group, never by an access entry (#28).
sudo install -d -o root -g root -m 0755 "$AGENT_DIR"

# **The SELinux module** (deploy/selinux.sh), before the service's units, so
# the service starts in its own domain.
say "selinux"
load_selinux_module "$BUILT/$SELINUX_MODULE.pp" "$(tuple_selinux_policy)" || die "the SELinux module could not be loaded, or a folder not labelled (said above)"
plan "$(selinux_plan)"

# **The weaver-admin service's units** (deploy/admin-service.sh, the operator
# contract section 8): laid, enabled, and started where both accounts they name
# stand. create-agent.sh starts them once it has made the accounts.
say "admin service"
for unit in $ADMIN_UNITS; do
  lay_admin_unit "$REPO/deploy/units" "$PREFIX/bin" "$unit" || die "$ADMIN_UNIT_DIR/$unit could not be laid"
  plan "laid $ADMIN_UNIT_DIR/$unit"
done
# The connectors' units, laid and neither enabled nor started: create-agent.sh
# enables an agent's gate-con, and the pairing its admin-con.
for p in "${CONNECTOR_LAY[@]}"; do
  [ "${p%/*}" != "$CONNECTOR_BIN" ] || continue
  lay_connectors "$BUILT" "$REPO/deploy/units" "$p" || die "$p could not be laid"
  plan "laid $p"
done
if admin_systemd; then
  # A service left running (a purge that kept the box's accounts stops none)
  # is restarted onto what this run laid. One that does not run is left as it
  # is.
  # shellcheck disable=SC2086
  enable_admin_service $ADMIN_UNITS || die "systemctl refused a step for the weaver-admin service's units, or one is not active, named above"
else
  plan "systemd does not manage this box: nothing enabled or started"
fi

# **The install tuple** (deploy/install-tuple.sh), read from what this run
# installed, the same record update-stack.sh writes after each install.
say "tuple"
TUPLE=$(install_tuple "$REPO" "$COMMIT" "$PREFIX/bin" "$PREFIX/lib" "$FEATURES" "$MEMBERS $SHELL_FILES" "${LIB_NAMES[*]}" "$LOOP_DIR" "$CONNECTOR_BIN")
printf '%s\n' "$TUPLE" | sed 's/^/   /'
printf '%s\n' "$TUPLE" | sudo tee "$STACK/install-tuple" >/dev/null
sudo chmod 0644 "$STACK/install-tuple"
plan "written to $STACK/install-tuple"

say "installed at $REV"
plan "next: deploy/create-agent.sh <name> --artifact <path> --sha256 <hex> --file-type <name> [--apply], one agent at a time"
plan "then: validate each agent with the validate verb of $(printf '%q' "$PREFIX/bin/weaver-admin") as root, and prove its load with deploy/verify-load.sh as root (deploy/HowToDeployANewAgent.md section 4)"
