#!/usr/bin/env bash
# Create one agent on this box: its accounts, its territory with the state
# store behind its member's seam, the declaration and the prompt draft in it,
# its root of admin configuration, and the sudo rule the weaver-admin account
# runs its verbs through, laying the box's three accounts where they are
# absent.
#
#   ./deploy/create-agent.sh fred --artifact /path/to.gguf --sha256 <hex> --file-type bf16            plan only
#   ./deploy/create-agent.sh fred --artifact /path/to.gguf --sha256 <hex> --file-type bf16 --apply    act
#
# **The base's sha256 and file-type are required** (weaver-types-Spec section
# 2): --sha256 takes the SHA-256 of the artifact's one file, or for a split
# or a directory, the files' digests comma-separated in the weights hash's
# order, which HowToDeployANewAgent.md section 2's command prints (a sort of
# whole paths does not give it), and --file-type takes bf16, f16 or q8_0. Both are written into the
# decode binding as the operator declares them, judged for their shape alone:
# the script reads no model file. `weaver-admin check-model <name>` confirms
# them against the files as root (weaver-admin-Spec section 4, the model's
# check at pairing).
#
# Options: --engine sqlite (the default, and the one engine since the service
# engine retired on the operator's ruling of 2026-10-02 on #1), --session <name>
# (default <name>-001), --spu <path> (this agent's SPU, in place of the
# stack record's `spu-binary`), --connector-role operator|observer (default
# operator: which command lines the agent's sudo rule grants the weaver-admin
# account), and
# --adapter <path> --adapter-sha256 <hex> --adapter-scale <number>
# --base-blake3 <hex>, all four or none, which write the binding's `adapter`
# table (weaver-spu adapter binding amendment ADP-1 and ADP-5), --devices
# <i,j,...> (the decoder's device ordinals in the box's PCI bus order, given
# order kept as shard order, default 0), --context-capacity <n> (the session's
# context in tokens, default 32768, at least the reply's bound), --reply-tokens
# <n> (the most tokens of one reply, default 4096, written as the declaration's
# max-tokens-per-turn), --turn-context continuous|independent
# (written only when given, and absent is continuous, #423), --home-quota
# <size> (a cap on the agent's home as an ext4 project quota, such as 512M,
# 64G or 2T in binary units, #585; without it the home is not capped),
# --tools <name,...> (the tools the agent is offered, written into the
# declaration's `tool-set`: sh, run_python and write_file, each once and in
# any order; without it the agent has none; a changed tool set makes a new
# agent, the operator's approval of 2026-12-24),
# --shell-con (shell-con's account and store, for an agent whose --tools names
# run_python or write_file, which refuses without it; without it neither is
# laid, the operator's approval of 2026-12-22), and
# --root-operator (root runs it, on a single-purpose appliance where root is
# the operator), and --schema <file> --schema-version <n> --schema-origin
# <string>, all three or none: the agent's schema, laid once it is admitted,
# or --no-schema in their place: no schema laid.
#
# **An option that takes a value is given once**: a second one refuses, the
# same value included, naming both values and taking neither, before anything
# is read or made. --apply, --shell-con and --root-operator take no value and may
# repeat.
#
# **Every agent gets a schema** (the operator's word of 2026-12-12): without
# --schema the script lays template 1, deploy/schema-template-1.toml, at
# version 1 with origin `weaveragent-template-1`. It lays it through
# `weaver-admin lay-schema <name>` as root once the root is admitted, so admin
# stays the one writer of `schema.toml` and the declaration's `[state-schema]`
# (weaver-admin-Spec section 4, the schema, laid). The script judges the
# file's size and the two values' shape before anything is made, and admin
# judges the grammar at the lay; a lay refused there leaves the agent made,
# without a schema, and says how to lay one.
#
# **The adapter's digests are the operator's declared claims**, taken from the
# conversion record and the fixture report, and this script computes nothing:
# the SPU checks both at admission (ADP-2). The adapter file takes the base's
# custody: owned outside the agent's uid, readable by it, not writable by it.
#
# Run it as the operator, never under sudo: the root's `operator` key names
# the uid this script runs as, and `--apply` asks for sudo itself for every
# root step. Nothing is written into the operator's home. **On a single-purpose
# appliance root is the operator** (the operator's ruling of 2026-11-16, #576):
# root runs it with `--root-operator`, the `operator` key is 0, the root steps
# run directly, and every look as another account goes through `runuser`.
#
# **The agent's root is `<admin base>/<name>/` and it is the admission.**
# Admin reads that directory and nothing shared, so this script writes every
# key admin requires into it, copied from the stack record `bootstrap-stack.sh`
# wrote at `/etc/weaver/stack/` (which admin never reads), plus the agent's own
# `territory` and `operator`, per weaver-admin-Spec section 9.
# The root is staged under a dot-name admin's name check refuses, and moved
# into place last, so a run that stops part way leaves no root admin would
# admit.
#
# **Each agent has one folder, named after it** (the operator's ruling of
# 2026-11-16 on the layout, #578): `<agent-directory>/<name>/`, root:root
# 0755, holding the territory `weaver-<name>/` and the agent's home `home/`
# side by side. On an appliance the base is the state drive, so both persist
# across image versions.
#
# **The whole agent lives in its territory** (the operator's ruling of
# 2026-10-07 on #1): `<agent-directory>/<name>/weaver-<name>/`, root's, holds the
# declaration `agent.toml` (root:weaver-<name>-admin 0640, which the
# operator edits with `sudoedit`), the prompt draft `system-prompt.md`
# (root:weaver-<name>-admin 0640), admin's own
# `admin.log` and `worker.log` once a verb has run, `save-points/` for the
# published save points and their manifest, beside the state room. The trace
# is not here: the worker's record streams to the weaver-admin service and on
# to Weaver Web. Root reads and writes root's files in root's directory, so no file
# admin writes stands where another principal could choose it. The territory
# itself is the state group's, `weaver-<name>-state` at 0710, which gives
# passage and lists nothing (the operator's ruling of 2026-10-08 on #1). The
# access group `weaver-<name>-admin` groups the files beneath it, the
# declaration, the draft, the logs and `save-points/` with the published save
# points, and reads them and never writes, so the weaver-admin account reads
# the declaration and a save point and can rewrite neither. The operator joins
# both groups to read without sudo.
#
# **The system prompt is state and not a field** (operator's ruling of
# 2026-10-06): the declaration carries no identity, and the prompt enters
# state through admin's `install-state` verb alone (`seed` its alias, whose
# removal moves to a later version, not yet named), read on its standard
# input while the agent is unloaded (the operator's rulings of 2026-12-02
# and 2026-12-11, weaver-admin-Spec section 4); the gate refuses every
# `system` line. This
# script writes the draft, `system-prompt.md` beside the declaration, which
# the operator installs from a root shell (deploy/HowToDeployANewAgent.md section
# 4), and never opens the gate.
#
# **One account and two groups beyond the agent's own, and shell-con's with
# --shell-con**, per weaver-admin-Spec sections 4, 6 and 9: the state member
# `weaver-<name>-state`; with --shell-con, shell-con `weaver-<name>-shellcon` that
# owns shell-con's store (weaver-gate-shell-con-contract sections 6 and 8, the
# operator's rulings of 2026-12-19 and 2026-12-22); the access group `weaver-<name>-admin`
# that groups the territory's files, and the gate group `weaver-<name>-gate`
# the gate's door is grouped to. No relay account and no trace group are laid (section 4); a
# stray of either name, left by an agent laid before the trace streamed to
# Weaver Web, refuses the creation until decommission.sh takes it down.
#
# **The box's three accounts** (weaver-admin-Spec section 2,
# weaver-gate-world-contract section 1 and weaver-admin-operator-contract
# section 8, the operator's rulings of 2026-11-10 and 2026-11-26):
# - `weaver-gatecon`, which runs gate-con and is the one uid the
#   access rule names, joins the agent's gate group, through which the gate's
#   door admits it, and never the agent's own group.
# - `weaver-admin`, the weaver-admin account, which runs the service
#   `weaver-admin-service`, joins the state and access groups, and is the one
#   user the sudo rule names.
# - `weaver-admincon`, which runs admin-con, holds its own group
#   alone: no rule, no group of an agent's and no reader role. It asks the
#   service on its socket, whose group is its own.
# Each is laid where it is absent and, where an account of the name stands,
# judged before it is used: a system account with no login shell, no home, a
# primary group of its own, and no group outside what its allow-list admits.
# None is ever laid per agent, and the names `gatecon`, `admincon` and `pair`,
# and every name beginning `admin`, are refused as agents' (weaver-admin-Spec
# section 4). The rule naming one caller is this script's convention, and
# nothing refuses a rule naming more (#70).
#
# **The sudo rule is strict** (weaver-admin-Spec section 2, the operator
# contract section 2): `/etc/sudoers.d/weaver-<name>` grants the weaver-admin
# account exactly this agent's fixed `weaver-admin <verb> <name>` command lines,
# as root, without a password, with no caller-chosen argument, no SETENV and
# no env_keep, and turns sudo's `pam_session` off for that user so a session
# never moves the invocation into another containment. Since #166 admin's
# start step moves a load into the agent's own scope (weaver-admin-Spec 6.1),
# leaving any session's containment, so a session would no longer break the
# agent's lifetime. It stays off because none is needed and the granted rule
# does not change (the operator contract section 2). The
# observer role grants `show`, `read-loop`, `read-prompt` and
# `list-save-points`, and the operator role adds `validate`, `load`,
# `unload`, `stop`, `save-point`, `restore`, `force-unload`, `install-loop`,
# `gate-request`, `gate-adopt`, `seed`, `check-model`, `lay-schema`,
# `install-state`, `release-turn`, `refuse-turn`, `install-tables`,
# `set-conversation`, `remove-loop`, `replay` and `keep-save-points`, the
# twenty-five lines `VERBS` below names, `seed` staying as `install-state`'s
# alias, whose removal moves to a later version, not yet named (the operator
# contract sections 2, 8.9, 8.11, 8.12, 8.13, 8.16 to 8.19, 8.21 and 8.22).
# The rule is checked with
# `visudo -cf` before any account is made and again before it is installed
# (#577). A delegated invocation reads admin's default base, sudo stripping
# WEAVER_ADMIN_CONFIG, so the rule drives an agent only under
# `/etc/weaver/admin`, and weaver-admin-service reads that base alone too: an
# agent made under another base is driven as root with WEAVER_ADMIN_CONFIG
# set, and the script says so.
#
# **The program creates nothing and this is why the script exists.** Admin's
# inventory refuses a missing home rather than building one, per
# `weaver-admin-Spec` section 4, so every part of an agent's territory is the
# operator's to make. This file is that act written down once instead of
# remembered.
#
# **Two accounts, because the wall is the room and one identity**, per
# `weaver-state-PRD` section 4: the member writes its save points into a state
# room it owns, and the agent's own uid cannot enter that room. That wall is
# verified at the end rather than assumed. No password exists anywhere in here.
#
# **The member's account is derived and no longer named**, as of 2026-09-15 and
# issue #545. `weaver-admin` resolves `weaver-<name>-state`, drops to it at the
# member's spawn and hands it the territory by chown, so this script cannot
# choose a weaker account. The `--member-identity` flag that named the choice
# while the code ran the member as root is refused rather than ignored.
set -euo pipefail

say()  { printf '\n== %s\n' "$*"; }
plan() { printf '   %s\n' "$*"; }
die()  { printf '\nREFUSED: %s\n' "$*" >&2; exit 1; }

NAME=${1:-}
shift || true
APPLY=0
ROOT_OPERATOR=0
ARTIFACT=""
BASE_SHA256=""
FILE_TYPE=""
SESSION=""
# **The engine is an election and not a constant**, written into the
# declaration, which `deploy/update-stack.sh` reconciles against what the build
# carries before it spends a build. **The embedded engine is the default**: it
# is the one engine this build provides, on the operator's rulings of
# 2026-10-02 on #1 (reversing #38, whose "no engine is the default" rested on
# two engines standing side by side) and 2026-10-05 (#86).
ENGINE=sqlite
SPU_OVERRIDE=""
CONNECTOR_ROLE=operator
ADAPTER=""
ADAPTER_SHA256=""
ADAPTER_SCALE=""
BASE_BLAKE3=""
# **The decoder's placement and context are the operator's choice at setup**
# (#580), so nobody edits the declaration by hand after this script writes it.
# The defaults are the header's. A value given empty is judged as given, so
# `--devices ""` refuses as the empty set rather than becoming the default, and
# TURN_CONTEXT stays unset until the flag gives it.
DEVICES=0
CONTEXT_CAPACITY=32768
unset TURN_CONTEXT
# **The most tokens of one reply**, which `--reply-tokens` sets.
MAX_TOKENS_PER_TURN=4096
# **The home's cap is unset until the flag gives it** (#585).
unset HOME_QUOTA
# **shell-con's parts are laid only for an agent made for shell-con** (the
# operator's approval of 2026-12-22): a plain drive still serves an agent that
# never runs Python.
SHELL_CON=0
# **The tool set is unset until the flag gives it**, so a TOOLS the caller's
# environment carries is not the flag.
unset TOOLS
# **The tools the parse registers, in its order**, and those shell-con
# answers (weaver-types-Spec section 2): crates/weaver-types/src/config.rs's
# REGISTERED_TOOLS and SHELL_CON_TOOLS, which test_plans.py pins these equal to.
TOOL_NAMES=(sh run_python write_file)
SHELL_CON_TOOL_NAMES=(run_python write_file)
# **The schema: template 1 unless all three options name another.**
SCHEMA_FILE='' SCHEMA_VERSION='' SCHEMA_ORIGIN='' SCHEMA_GIVEN=0 NO_SCHEMA=0
# **An option that takes a value is given once**, judged here for every option
# but those named: the switches, which may repeat, and the schema's four, which
# are counted and refuse below in their own words. So a new option is judged
# with no line of its own. The last of two would be taken with no word, and
# `--connector-role observer --connector-role operator` would widen the sudo
# rule. What was given is kept apart from the variables, whose defaults stand
# before the loop. No value here is a secret: they are paths, digests, names,
# counts and sizes. An option with no value after it is left to its own arm.
declare -A GIVEN=()
while [ $# -gt 0 ]; do
  case "$1" in
    --apply|--shell-con|--runner|--root-operator|--no-schema|--schema|--schema-version|--schema-origin) ;;
    --*)
      if [ $# -ge 2 ]; then
        [ -z "${GIVEN[$1]+given}" ] \
          || die "$1 is given twice, ${GIVEN[$1]@Q} and then ${2@Q}, and neither is taken: give it once (a list is one value, comma-separated)"
        GIVEN[$1]=$2
      fi ;;
  esac
  case "$1" in
    --apply)    APPLY=1 ;;
    --root-operator) ROOT_OPERATOR=1 ;;
    # **The value is required before the shift consumes it.** Without the
    # arity check the inline shift runs past the end of the list and `set -e`
    # exits with no message at all, which is a worse answer than the refusal
    # below.
    --artifact) [ $# -ge 2 ] || die "--artifact needs a path"; ARTIFACT=$2; shift ;;
    --sha256)    [ $# -ge 2 ] || die "--sha256 needs a digest, or digests comma-separated"; BASE_SHA256=$2; shift ;;
    --file-type) [ $# -ge 2 ] || die "--file-type needs bf16, f16 or q8_0"; FILE_TYPE=$2; shift ;;
    --session)  [ $# -ge 2 ] || die "--session needs a name"; SESSION=$2; shift ;;
    --member-identity) die "--member-identity is retired as of 2026-09-15, issue #545. The
   member's account is weaver-<name>-state, derived by weaver-admin from the
   agent's name. An agent made before this date is recreated with create-agent.sh
   after its take-down by deploy/HowToDeployANewAgent.md section 7." ;;
    --engine)   [ $# -ge 2 ] || die "--engine needs a name"; ENGINE=$2; shift ;;
    --spu)      [ $# -ge 2 ] || die "--spu needs a path"; SPU_OVERRIDE=$2; shift ;;
    --declaration-directory) die "--declaration-directory is retired on the operator's ruling of 2026-10-07 on #1:
   the declaration lives in the agent's territory, <agent-directory>/<name>/weaver-<name>/agent.toml,
   root's, edited with sudoedit, and nothing is written into the operator's home." ;;
    --connector-role) [ $# -ge 2 ] || die "--connector-role needs operator or observer"; CONNECTOR_ROLE=$2; shift ;;
    --adapter)        [ $# -ge 2 ] || die "--adapter needs a path"; ADAPTER=$2; shift ;;
    --adapter-sha256) [ $# -ge 2 ] || die "--adapter-sha256 needs a digest"; ADAPTER_SHA256=$2; shift ;;
    --adapter-scale)  [ $# -ge 2 ] || die "--adapter-scale needs a number"; ADAPTER_SCALE=$2; shift ;;
    --base-blake3)    [ $# -ge 2 ] || die "--base-blake3 needs a digest"; BASE_BLAKE3=$2; shift ;;
    --devices)          [ $# -ge 2 ] || die "--devices needs device ordinals, such as 0 or 0,1"; DEVICES=$2; shift ;;
    --context-capacity) [ $# -ge 2 ] || die "--context-capacity needs a count of tokens"; CONTEXT_CAPACITY=$2; shift ;;
    --reply-tokens)     [ $# -ge 2 ] || die "--reply-tokens needs a count of tokens"; MAX_TOKENS_PER_TURN=$2; shift ;;
    --turn-context)     [ $# -ge 2 ] || die "--turn-context needs continuous or independent"; TURN_CONTEXT=$2; shift ;;
    --home-quota)       [ $# -ge 2 ] || die "--home-quota needs a size, such as 64G"; HOME_QUOTA=$2; shift ;;
    --tools)            [ $# -ge 2 ] || die "--tools needs tool names, such as sh or sh,run_python"; TOOLS=$2; shift ;;
    --shell-con)           SHELL_CON=1 ;;
    --runner) die "--runner is retired: the program is shell-con, so give --shell-con" ;;
    --schema)           [ $# -ge 2 ] || die "--schema needs a path"; SCHEMA_FILE=$2; SCHEMA_GIVEN=$((SCHEMA_GIVEN + 1)); shift ;;
    --schema-version)   [ $# -ge 2 ] || die "--schema-version needs a count"; SCHEMA_VERSION=$2; SCHEMA_GIVEN=$((SCHEMA_GIVEN + 1)); shift ;;
    --schema-origin)    [ $# -ge 2 ] || die "--schema-origin needs a string"; SCHEMA_ORIGIN=$2; SCHEMA_GIVEN=$((SCHEMA_GIVEN + 1)); shift ;;
    --no-schema)        NO_SCHEMA=$((NO_SCHEMA + 1)) ;;
    *) printf 'unknown argument: %s\n' "$1" >&2; exit 2 ;;
  esac
  shift
done


# The name is a unix user, a group and a directory, so it is bounded to what
# all three accept without quoting.
[ -n "$NAME" ] || die "name the agent: create-agent.sh <name> --artifact <path> --sha256 <hex> --file-type <name>"
[[ "$NAME" =~ ^[a-z][a-z0-9]{1,15}$ ]] || die "the name is lowercase letters and digits, 2 to 16 characters: '$NAME'"
# **The box's connector accounts' names are not agents'** (weaver-admin-Spec
# section 4): an agent named gatecon would own weaver-gatecon, the caller of
# every gate on the box, as its own identity. So it is with pair, whose account
# the appliance runs its pairing under. Admin refuses the three names too.
# **Nor is a name beginning admin, or stack** (weaver-admin-Spec section 4):
# the agent's own folder /etc/weaver/<name>/ stands beside admin's config
# bases, which decommission.sh discovers as every /etc/weaver/admin*, and the
# stack's record /etc/weaver/stack.
case "$NAME" in
  gatecon|admincon) die "'$NAME' is reserved: weaver-$NAME is the box's $NAME account (weaver-admin-Spec section 4), so no agent takes the name" ;;
  pair) die "'$NAME' is reserved: weaver-$NAME is the account the appliance runs its pairing under (weaver-admin-Spec section 4), so no agent takes the name" ;;
  admin*|stack) die "'$NAME' is reserved: /etc/weaver/$NAME would stand among admin's config bases (every /etc/weaver/admin*) or as the stack's record (/etc/weaver/stack) (weaver-admin-Spec section 4), so no agent takes the name" ;;
esac
[ -n "$ARTIFACT" ] || die "name the artifact the decoder binds: --artifact <path>"
SESSION=${SESSION:-$NAME-001}
# **The session and the artifact are written into TOML strings, so a value a
# basic string cannot carry as it stands is refused here**, before any
# account, database or file is made. A double quote ends the string early, a
# backslash begins an escape that changes the value, and a control character
# is either refused by TOML or ends the line, so `--session 'trial"2'` would
# write `session = "trial"2"`. Neither value needs any of the three. The
# control character is refused on a second ground too: weaver-types-Spec
# section 2 elects that a path in a declaration carries none, because every
# reader in the suite, admin's parser, this script's shell and the harness,
# must agree on what a path is, and admin refuses a declared path carrying
# one by name.
# **The schema is named whole or not at all**, each of the three options
# once, and template 1 where none is given (the operator's word of
# 2026-12-12). The values take `[state-schema]`'s rules (weaver-types-Spec
# section 2.1): a version from 1 to 2^63 - 1 with no leading zero, an origin
# of 1 to 255 printable ASCII bytes, and a file of 1 to 65536 bytes read
# here, before anything is made. The grammar is admin's to judge at the lay.
# **--no-schema lays none** (the planning seat's note of 2026-12-12, on the
# one move): the move that puts the agent, its state and its loop on an
# appliance lays Weaver Web's staged schema through admin-con's lay_schema,
# and a laid schema is never replaced, so the agent it makes carries none
# until then. It stands alone, once, with none of the three.
if [ "$NO_SCHEMA" -gt 0 ]; then
  [ "$NO_SCHEMA" -eq 1 ] && [ "$SCHEMA_GIVEN" -eq 0 ] \
    || die "--no-schema is given once, and with none of --schema, --schema-version and --schema-origin"
elif [ "$SCHEMA_GIVEN" -eq 0 ]; then
  SCHEMA_FILE="$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")/schema-template-1.toml"
  SCHEMA_VERSION=1 SCHEMA_ORIGIN=weaveragent-template-1
elif [ "$SCHEMA_GIVEN" -ne 3 ] || [ -z "$SCHEMA_FILE" ] || [ -z "$SCHEMA_VERSION" ] || [ -z "$SCHEMA_ORIGIN" ]; then
  die "--schema, --schema-version and --schema-origin are given together, each once, none of them for template 1, or --no-schema alone"
fi
if [ "$NO_SCHEMA" -eq 0 ]; then
  [[ "$SCHEMA_VERSION" =~ ^[1-9][0-9]{0,18}$ ]] && python3 -c 'import sys; sys.exit(0 if int(sys.argv[1]) < 2**63 else 1)' "$SCHEMA_VERSION" \
    || die "--schema-version is an integer from 1 to 2^63 - 1 with no leading zero: '$SCHEMA_VERSION'"
  [ "${#SCHEMA_ORIGIN}" -le 255 ] && [[ "$(printf '%s' "$SCHEMA_ORIGIN" | LC_ALL=C tr -cd '\40-\176')" == "$SCHEMA_ORIGIN" ]] \
    || die "--schema-origin is 1 to 255 printable ASCII bytes: '$SCHEMA_ORIGIN'"
  [ -f "$SCHEMA_FILE" ] && [ -r "$SCHEMA_FILE" ] || die "the schema file $SCHEMA_FILE is not a regular file this account reads"
  SCHEMA_BYTES=$(stat -L -c '%s' -- "$SCHEMA_FILE") || die "the schema file $SCHEMA_FILE cannot be read"
  [ "$SCHEMA_BYTES" -ge 1 ] && [ "$SCHEMA_BYTES" -le 65536 ] \
    || die "the schema file $SCHEMA_FILE is $SCHEMA_BYTES bytes, and a schema is 1 to 65536"
  # From standard input: GNU sha256sum escapes a file name holding a backslash or
  # a line feed, and prefixes its line with one (install-tuple.sh says the same).
  SCHEMA_SHA256=$(sha256sum < "$SCHEMA_FILE" | cut -d' ' -f1)
fi
# **An adapter is declared whole or not at all**, per ADP-1: the table is
# closed and every member required, so a partial set is refused here, naming
# what is missing, rather than by the parse after every account is made.
ADAPTER_GIVEN=0
for given in "$ADAPTER" "$ADAPTER_SHA256" "$ADAPTER_SCALE" "$BASE_BLAKE3"; do
  [ -z "$given" ] || ADAPTER_GIVEN=$((ADAPTER_GIVEN + 1))
done
if [ "$ADAPTER_GIVEN" -ne 0 ] && [ "$ADAPTER_GIVEN" -ne 4 ]; then
  missing=""
  [ -n "$ADAPTER" ] || missing="$missing --adapter"
  [ -n "$ADAPTER_SHA256" ] || missing="$missing --adapter-sha256"
  [ -n "$ADAPTER_SCALE" ] || missing="$missing --adapter-scale"
  [ -n "$BASE_BLAKE3" ] || missing="$missing --base-blake3"
  die "an adapter takes all four of --adapter, --adapter-sha256, --adapter-scale and --base-blake3, and this run is missing:$missing"
fi
TOML_STRINGS=("session:$SESSION" "artifact:$ARTIFACT")
[ "$ADAPTER_GIVEN" -eq 0 ] || TOML_STRINGS+=("adapter:$ADAPTER")
for pair in "${TOML_STRINGS[@]}"; do
  field=${pair%%:*} value=${pair#*:}
  if [[ "$value" == *[\"\\]* || "$value" =~ [[:cntrl:]] ]]; then
    die "the $field '$value' carries a double quote, a backslash or a control character, which the declaration's TOML string cannot hold as written"
  fi
done
# **The base's two members, judged for their shape and nothing more**
# (weaver-types-Spec section 2), each refused here as the parse refuses it.
# One digest is written as a string, several as a list, each 64 lowercase
# hexadecimal characters. How many files the artifact holds is
# `check-model`'s to judge, since the script reads no model file.
[ -n "$BASE_SHA256" ] || die "name the base's SHA-256 the check confirms: --sha256 <hex>, or <hex>,<hex>,... for a split or a directory"
[ -n "$FILE_TYPE" ] || die "name the base's precision: --file-type bf16, f16 or q8_0"
# A line break would end the read at the first line and drop the rest
# unjudged, so the whole argument is judged for one first.
[[ "$BASE_SHA256" != *$'\n'* && "$BASE_SHA256" != *$'\r'* ]] \
  || die "--sha256 is 64 lowercase hexadecimal characters, or several comma-separated, on one line"
IFS=, read -r -a BASE_DIGESTS <<<"$BASE_SHA256"
[[ "$BASE_SHA256" != *, && "$BASE_SHA256" != ,* && "$BASE_SHA256" != *,,* ]] \
  || die "--sha256 is 64 lowercase hexadecimal characters, or several comma-separated: '$BASE_SHA256'"
for digest in "${BASE_DIGESTS[@]}"; do
  [[ "$digest" =~ ^[0-9a-f]{64}$ ]] \
    || die "--sha256 is 64 lowercase hexadecimal characters, or several comma-separated: '$BASE_SHA256'"
done
case "$FILE_TYPE" in
  bf16|f16|q8_0) ;;
  *) die "--file-type is bf16, f16 or q8_0: '$FILE_TYPE'" ;;
esac
if [ "${#BASE_DIGESTS[@]}" -eq 1 ]; then
  SHA256_TOML="\"${BASE_DIGESTS[0]}\""
else
  SHA256_TOML="[$(printf '"%s", ' "${BASE_DIGESTS[@]}" | sed 's/, $//')]"
fi
if [ "$ADAPTER_GIVEN" -eq 4 ]; then
  # The digests are written as the parse requires them, 64 lowercase
  # hexadecimal characters. The scale is written bare into TOML, which would
  # take `nan` or `inf` as floats the parse then refuses with a worse account,
  # so it is a finite decimal in TOML's own number grammar (no leading zero,
  # an integer within i64) that narrows to a finite f32.
  command -v python3 >/dev/null || die "python3 is not on PATH, and the adapter's scale is checked with it"
  [[ "$ADAPTER_SHA256" =~ ^[0-9a-f]{64}$ ]] || die "--adapter-sha256 is 64 lowercase hexadecimal characters: '$ADAPTER_SHA256'"
  [[ "$BASE_BLAKE3" =~ ^[0-9a-f]{64}$ ]] || die "--base-blake3 is 64 lowercase hexadecimal characters: '$BASE_BLAKE3'"
  # At least 0, as the declaration's scale is (the adapter scale amendment
  # SCL-1): a sign of + or none, and - only on a zero, which is 0.
  [[ "$ADAPTER_SCALE" =~ ^(\+?(0|[1-9][0-9]*)(\.[0-9]+)?|-0(\.0+)?)$ ]] \
    && python3 -c 'import sys; v = sys.argv[1]; n = float(v) if "." in v else int(v); sys.exit(0 if (isinstance(n, float) or -2**63 <= n < 2**63) and abs(float(n)) <= 3.4028234663852886e38 else 1)' "$ADAPTER_SCALE" 2>/dev/null \
    || die "--adapter-scale is a finite decimal number at least 0 within f32's range, such as 1.0 or 0.7: '$ADAPTER_SCALE'"
fi
# The SPU path is one line of a key file admin reads, so it is absolute and
# carries no control character, on the ground the paragraph above gives.
if [ -n "$SPU_OVERRIDE" ]; then
  [[ "$SPU_OVERRIDE" == /* ]] || die "--spu takes an absolute path: '$SPU_OVERRIDE'"
  [[ "$SPU_OVERRIDE" =~ [[:cntrl:]] ]] && die "--spu carries a control character, which a key file cannot hold as one line"
fi
case "$CONNECTOR_ROLE" in
  operator) VERBS="show validate load unload stop save-point restore force-unload read-loop install-loop gate-request gate-adopt seed read-prompt list-save-points check-model lay-schema install-state release-turn refuse-turn install-tables set-conversation remove-loop replay keep-save-points" ;;
  observer) VERBS="show read-loop read-prompt list-save-points" ;;
  *) die "--connector-role is operator or observer: '$CONNECTOR_ROLE'" ;;
esac
# **The decoder's three values refuse here what a load refuses without the
# model or the cards**, before anything is made (#580). The parse refuses an
# empty device set and a turn-context outside its two words (weaver-types-Spec
# section 2). The SPU's admission refuses a repeated ordinal and a capacity
# that is not a count below 2^32, and either engine refuses a capacity of zero.
# Each value is written as a TOML integer, which takes no leading zero. An
# ordinal the box has no card for, whether the family spans the devices, and
# whether each card has room are the SPU's to judge at the load, and
# verify-load.sh's to show.
U32_MAX=4294967295
[[ "$DEVICES" =~ ^(0|[1-9][0-9]{0,9})(,(0|[1-9][0-9]{0,9}))*$ ]] \
  || die "--devices is a comma-separated list of device ordinals in the box's PCI bus order, such as 0 or 0,1, with no spaces or leading zeros: '$DEVICES'"
declare -A SEEN_DEVICE=()
IFS=, read -r -a DEVICE_LIST <<< "$DEVICES"
for d in "${DEVICE_LIST[@]}"; do
  (( d <= U32_MAX )) || die "--devices takes ordinals from 0 to $U32_MAX: '$d'"
  [ -z "${SEEN_DEVICE[$d]:-}" ] || die "--devices names ordinal $d twice, and the SPU refuses a repeated device"
  SEEN_DEVICE[$d]=1
done
DEVICES_TOML=${DEVICES//,/, }
[[ "$CONTEXT_CAPACITY" =~ ^[1-9][0-9]{0,9}$ ]] && (( CONTEXT_CAPACITY <= U32_MAX )) \
  || die "--context-capacity is a count of tokens from 1 to $U32_MAX, with no leading zero: '$CONTEXT_CAPACITY'"
[[ "$MAX_TOKENS_PER_TURN" =~ ^[1-9][0-9]{0,9}$ ]] && (( MAX_TOKENS_PER_TURN <= U32_MAX )) \
  || die "--reply-tokens is a count of tokens from 1 to $U32_MAX, with no leading zero: '$MAX_TOKENS_PER_TURN'"
# **The script's own consistency rule, not a load's** (the Planner's ruling
# of 2026-11-16 on #580): no load compares the two, but a capacity below the
# turn's ceiling this script writes into the same declaration contradicts it,
# a turn allowed more tokens than the whole context holds.
(( CONTEXT_CAPACITY >= MAX_TOKENS_PER_TURN )) \
  || die "--context-capacity $CONTEXT_CAPACITY is below the max-tokens-per-turn of $MAX_TOKENS_PER_TURN this script writes into the same declaration: give at least $MAX_TOKENS_PER_TURN, or a lower --reply-tokens"
# **The home's cap is a whole size in binary units** (#585), set as setquota's
# block limit, which counts kibibytes, and an inode limit of one per 16 KiB of
# it, ext4's default ratio (the Planner's ruling of 2026-11-16), so the cap
# bounds the count of files as well as their space.
HOME_QUOTA_KIB="" HOME_QUOTA_INODES=""
if [ -n "${HOME_QUOTA+given}" ]; then
  [[ "$HOME_QUOTA" =~ ^([1-9][0-9]{0,6})([MGT])$ ]] \
    || die "--home-quota is a whole size in mebibytes, gibibytes or tebibytes, such as 512M, 64G or 2T, with no leading zero: '$HOME_QUOTA'"
  case ${BASH_REMATCH[2]} in
    M) HOME_QUOTA_KIB=$(( BASH_REMATCH[1] * 1024 )) ;;
    G) HOME_QUOTA_KIB=$(( BASH_REMATCH[1] * 1024 * 1024 )) ;;
    T) HOME_QUOTA_KIB=$(( BASH_REMATCH[1] * 1024 * 1024 * 1024 )) ;;
  esac
  HOME_QUOTA_INODES=$(( HOME_QUOTA_KIB / 16 ))
fi
if [ -z "${TURN_CONTEXT+given}" ]; then
  TURN_CONTEXT_LINE="" TURN_CONTEXT_SHOWN="continuous (absent, so not written)"
else
  case "$TURN_CONTEXT" in
    continuous|independent) TURN_CONTEXT_LINE="
turn-context = \"$TURN_CONTEXT\"" TURN_CONTEXT_SHOWN=$TURN_CONTEXT ;;
    *) die "--turn-context is continuous or independent: '$TURN_CONTEXT'" ;;
  esac
fi
# **The tool set is judged as the parse judges it** (weaver-types-Spec section
# 2), before anything is made: registered names, each once. An empty item
# refuses, and so does an empty list, since a caller whose list came out empty
# by mistake would make an agent with no tools, and a changed tool set makes a
# new agent (the operator's approval of 2026-12-24). The names are written in
# the registered order, so one set has one text.
named_in() { # named_in WORD NAME...: whether WORD is one of the names
  local word=$1 name
  shift
  for name in "$@"; do [ "$name" != "$word" ] || return 0; done
  return 1
}
TOOL_SET=() SHELL_CON_ELECTED=() TOOL_SET_TOML="" TOOLS_SHOWN="none (no --tools)"
if [ -n "${TOOLS+given}" ]; then
  declare -A SEEN_TOOL=()
  rest="$TOOLS,"
  while [ -n "$rest" ]; do
    tool=${rest%%,*} rest=${rest#*,}
    [ -n "$tool" ] || die "--tools holds an empty item: '$TOOLS'. It is a comma-separated list of ${TOOL_NAMES[*]}, and an agent with no tools is made without it"
    named_in "$tool" "${TOOL_NAMES[@]}" || die "--tools names '$tool', which is no registered tool: they are ${TOOL_NAMES[*]}, comma-separated with no spaces"
    [ -z "${SEEN_TOOL[$tool]:-}" ] || die "--tools names $tool twice, and the parse refuses a repeated tool"
    SEEN_TOOL[$tool]=1
  done
  for tool in "${TOOL_NAMES[@]}"; do
    [ -n "${SEEN_TOOL[$tool]:-}" ] || continue
    TOOL_SET+=("$tool")
    TOOL_SET_TOML="$TOOL_SET_TOML${TOOL_SET_TOML:+, }\"$tool\""
    ! named_in "$tool" "${SHELL_CON_TOOL_NAMES[@]}" || SHELL_CON_ELECTED+=("$tool")
  done
  TOOLS_SHOWN="${TOOL_SET[*]}"
fi
# **A shell-con tool needs --shell-con, and --tools does not imply it**: shell-con
# is an account, a folder and a demand on the drive, so the caller asks for it
# by name, and a list alone never lays an account. Without them every load
# would refuse the agent (weaver-admin-Spec section 9).
[ "${#SHELL_CON_ELECTED[@]}" -eq 0 ] || [ "$SHELL_CON" -eq 1 ] \
  || die "--tools names ${SHELL_CON_ELECTED[*]}, which shell-con answers, so give --shell-con too: it lays shell-con's account and folder, without which every load refuses the agent"
# **The operator is the account running this script, or root where root is the
# operator.** On a workstation the operator is the user's own account, which
# can sudo: the root's `operator` key names their uid, and every root step below
# asks for sudo itself. **On a single-purpose appliance root is the operator**
# (the operator's ruling of 2026-11-16, #576), and `--root-operator` says so:
# the key is 0, every root step runs directly, and every look as another
# account goes through `runuser`, so root needs no sudoers line of its own. The
# flag is explicit, so a workstation run as root by accident still refuses. The
# gate does not admit the operator either way: its rule names the box's
# gate-con account alone (weaver-gate-world-contract section 1).
# **sudo is a workstation's**: on the appliance root runs this from its own
# login, so a run through sudo from another account is an operator's account
# and never takes the flag (#576 self-check). Root through its own sudo
# (`sudo -i`, SUDO_USER=root) is still root (the Planner's grade of #583).
if [ "$ROOT_OPERATOR" -eq 1 ]; then
  [ "$(id -u)" -eq 0 ] || die "--root-operator is for root, on a single-purpose appliance where root is the operator: run it as root, or drop the flag and run it as the operator"
  [ -z "${SUDO_USER:-}" ] || [ "$SUDO_USER" = root ] || die "--root-operator is for root's own login on a single-purpose appliance, not sudo from $SUDO_USER: on a workstation run it as $SUDO_USER, without sudo and without the flag"
elif [ "$(id -u)" -eq 0 ]; then
  [ -z "${SUDO_USER:-}" ] || [ "$SUDO_USER" = root ] || die "run as the operator, not under sudo: the root's operator key names this uid, and --apply asks for sudo itself"
  die "run as the operator, not as root: the root's operator key names this uid, and --apply asks for sudo itself. On a single-purpose appliance, where root is the operator, run it as root with --root-operator"
fi


# **An engine this script cannot provision is refused here rather than written
# into a declaration.** `weaver-types` admits `sqlite` alone and refuses any
# other engine at the parse, `none` included since the operator's ruling of
# 2026-12-02 (weaver-types-Spec section 2), which would come after every
# account had been made. No engine is refused by its own name (#86).
case "$ENGINE" in
  sqlite) ;;
  *) die "$ENGINE is not an engine this build provides: weaver-types admits sqlite alone, the default." ;;
esac

if [ "$ROOT_OPERATOR" -eq 1 ]; then
  OPERATOR=root
  OPERATOR_UID=0
else
  OPERATOR=$(id -un)
  OPERATOR_UID=$(id -u)
fi
AGENT_USER="weaver-$NAME"          # the agent's own uid: the worker's identity
MEMBER_USER="weaver-$NAME-state"   # the member's uid: owns the state room
STATE_GROUP="$MEMBER_USER"         # the member's primary group: the territory's, passage alone
SHELL_CON_USER="weaver-$NAME-shellcon"  # shell-con's uid: owns shell-con's store
STRAY_TRACE_GROUP="weaver-$NAME-trace"   # never laid: one standing, an older agent's, refuses
STRAY_RELAY_USER="weaver-$NAME-relay"    # never laid: one standing, an older agent's, refuses
ACCESS_GROUP="weaver-$NAME-admin"  # the territory's files' group: reads, never writes
GATE_GROUP="weaver-$NAME-gate"     # the gate's door's group: gate-con holds it, never the agent
GATECON_USER=weaver-gatecon        # the box's gate-con account: the one uid the access rule names
ADMINCON_USER=weaver-admincon      # the box's admin-con account: its own group alone, it asks the service
ADMIN_USER=weaver-admin            # the weaver-admin account: the service's, the reader, and the sudo rule's one user
SUDO_RULE="/etc/sudoers.d/weaver-$NAME"
ADMIN_BASE=${WEAVER_ADMIN_CONFIG:-/etc/weaver/admin}
# **The base in its one plain spelling, before anything is derived from it**
# (#667's review): the served base, the warning and the probe compare it as a
# string, so /etc/weaver/admin/ or /etc/weaver//admin would be taken as a base
# the service does not serve, and its agent left undriven. The spelling is
# normalized without following links (-s), so a base reached through a link
# keeps the name the service and the rule use.
plain_base=$(realpath -m -s -- "$ADMIN_BASE") || die "the admin base $ADMIN_BASE could not be resolved"
[ "$plain_base" = "$ADMIN_BASE" ] \
  || die "the admin base $ADMIN_BASE is not in its plain spelling, $plain_base: name it as $plain_base"
STACK=${WEAVER_STACK_RECORD:-/etc/weaver/stack}
# The record the appliance image lays (deploy/appliance/make/seal); no other
# machine has it.
APPLIANCE_RECORD=${WEAVER_APPLIANCE_RECORD:-/etc/weaver-appliance/MANIFEST}
AGENT_ROOT="$ADMIN_BASE/$NAME"
STAGE="$ADMIN_BASE/.$NAME.partial"
# **The agent's own folder beside the admin base** (weaver-admin-Spec section
# 4): /etc/weaver/<name>/ where the base is /etc/weaver/admin, root:root 0755.
# Admin's load looks in it for the loop folder loop/, which this script never
# lays: the operator installs the first loop through `weaver-admin
# install-loop`, and a serving load refuses the agent until then.
ETC_FOLDER="$(dirname -- "$ADMIN_BASE")/$NAME"
# **Gate-con's part of the agent's folder** (weaver-admin-Spec section 4, the
# operator's rulings of 2026-11-25 and 2026-11-26): one folder holding
# gate-con's config and key, `root:weaver-gatecon 0750`, which weaver-admin
# reads through one access entry of its own, `r-x` (77 (e)). The root program's
# `gate-request` writes the key there and `gate-adopt` lays the config, each
# named to it by the agent's root's `gate-con-config` and `gate-con-key`, the
# names gate-con's unit reads. **Laid only where the stack record names
# `gate-con-binary`**, which bootstrap-stack.sh, update-stack.sh and, on a
# carried box, install-carry.sh write (deploy/connectors.sh). Without it, on a
# stack from before they laid the connectors, the agent has no part, and both
# lines refuse `ConfigInvalid` naming `gate-con-binary`.
GATE_PART="$ETC_FOLDER/gate"
# **Gate-con's start** (the brief's decision 2): the agent's instance of the
# `.path` template that the stack laid waits for the config and
# starts the service when `gate-adopt` lays it. This script enables that
# instance alone, where the template stands; admin starts no unit.
GATE_PATH_TEMPLATE=weaver-web-gate-con@.path
GATE_PATH_UNIT="weaver-web-gate-con@$NAME.path"
GATE_CONFIG="$GATE_PART/gate-con.toml"
GATE_KEY="$GATE_PART/gate-con.key"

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

trim() {
  local value=$1
  value=${value#"${value%%[![:space:]]*}"}
  value=${value%"${value##*[![:space:]]}"}
  printf '%s' "$value"
}
# **The stack record is read without privilege in both modes.** It is
# root-owned and world-readable by construction, holds no secret, and every
# value the declaration renders from it must be known before sudo is asked
# for. A key that is absent, empty or unreadable refuses by name; only the
# optional keys may be absent.
REQUIRED_KEYS="worker-binary spu-binary gate-binary coordination-root"
OPTIONAL_KEYS="headroom-bytes library-path load-bound-seconds shell-binary gate-con-binary shell-con-binary python-interpreter"
stack_key() { # stack_key KEY required|optional
  local file="$STACK/$1" value
  [ -d "$STACK" ] || die "no stack record at $STACK: bootstrap-stack.sh writes it"
  if [ ! -e "$file" ] && [ ! -L "$file" ]; then
    [ "$2" = optional ] && return 0
    die "no $1 in the stack record $STACK"
  fi
  value=$(cat -- "$file") || die "cannot read $file"
  value=$(trim "$value")
  [ -n "$value" ] || die "empty $1 in the stack record $STACK"
  printf '%s' "$value"
}
[ -d "$STACK" ] || die "no stack record at $STACK: bootstrap-stack.sh writes it"
# **The stack record is judged before any value of it is trusted**: the record
# and every entry in it held closed by admin's rule, since a root step below
# acts on the paths it names (the walk of 2026-10-01, #45 round 11).
bad=$(held_closed "$STACK") || die "the stack record $STACK is not held closed by root at $bad"
for entry in "$STACK"/*; do
  bad=$(held_closed "$entry") || die "the stack record's $entry is not held closed by root at $bad"
done
for key in $REQUIRED_KEYS; do stack_key "$key" required >/dev/null || exit 1; done
for key in $OPTIONAL_KEYS; do stack_key "$key" optional >/dev/null || exit 1; done
AGENT_DIR=$(stack_key agent-directory required) || exit 1
# **The install prefix is a script-required key, read here and never copied
# into the root.** It was read only in the closing message, inside a command
# substitution whose refusal ended the subshell alone, so an absent prefix
# refused on stderr after everything was provisioned and the run still
# succeeded (Codex on #45).
PREFIX=$(stack_key prefix required) || exit 1
source "$(dirname "${BASH_SOURCE[0]}")/retired-python.sh"
# ADMIN_UNIT_DIR and admin_systemd: where the stack laid the weaver-admin
# service's units, and whether systemd manages the box.
source "$(dirname "${BASH_SOURCE[0]}")/admin-service.sh"
source "$(dirname "${BASH_SOURCE[0]}")/selinux.sh"
# **The models root** (weaver-admin-Spec section 9): the stack record's
# `models-root` where it names one, judged here as bootstrap-stack.sh judges
# `--models-root`, or the model mount /mnt/weaver/models, written into the
# agent's root either way, so admin reads the root's value and never the
# record. `check-model` reads the artifact beneath it or `<prefix>/models`.
MODELS_ROOT=$(stack_key models-root optional) || exit 1
if [ -n "$MODELS_ROOT" ]; then
  refusal=$(models_root_refusal "$MODELS_ROOT" "$ADMIN_BASE" "$AGENT_DIR")
  [ -z "$refusal" ] || die "the stack record's models-root: $refusal"
else
  MODELS_ROOT=$MODELS_ROOT_DEFAULT
fi
# The helper's settle reaches systemctl as this script reaches root.
admin_root() {
  root "$@"
}
# **The weaver-admin service's step applies to this agent** where its base is
# the one the service serves, the stack laid both units, and systemd manages
# the box: the plan and the step below run under it, and the note gives the
# service's remedy under it alone.
# **A base that is the served base under another name is refused** (#667's
# review): the spelling check above follows no link, so a link to
# /etc/weaver/admin would pass it and then be taken as a base the service does
# not serve, and its agent left undriven. Both are resolved through their
# links here, and a base that resolves to the served base is named by it.
served_resolved=$(realpath -m -- "$ADMIN_SERVED_BASE") || die "the served admin base $ADMIN_SERVED_BASE could not be resolved"
base_resolved=$(realpath -m -- "$ADMIN_BASE") || die "the admin base $ADMIN_BASE could not be resolved"
[ "$ADMIN_BASE" = "$ADMIN_SERVED_BASE" ] || [ "$base_resolved" != "$served_resolved" ] \
  || die "the admin base $ADMIN_BASE is the base the weaver-admin service serves, $ADMIN_SERVED_BASE, under another name: name it as $ADMIN_SERVED_BASE"
service_step_applies() {
  [ "$ADMIN_BASE" = "$ADMIN_SERVED_BASE" ] && [ -f "$ADMIN_UNIT_DIR/weaver-admin.socket" ] \
    && [ -f "$ADMIN_UNIT_DIR/weaver-admin.service" ] && admin_systemd
}
WORKER_BINARY=$(stack_key worker-binary required) || exit 1
SPU_BINARY=${SPU_OVERRIDE:-$(stack_key spu-binary required)} || exit 1
refuse_python_binary "$WORKER_BINARY" "the stack's worker-binary"
refuse_python_binary "$SPU_BINARY" "this agent's spu-binary"
GATE_CON_BINARY=$(stack_key gate-con-binary optional) || exit 1
if [ -n "$GATE_CON_BINARY" ]; then
  # **Judged by admin-service.sh's gate_con_refusal**, the gate lines' own
  # shape, since the file may have changed since the install: a part laid for a binary the lines refuse is never used.
  refusal=$(gate_con_refusal "$GATE_CON_BINARY")
  [ -z "$refusal" ] || die "the stack record's gate-con-binary: $refusal"
  # **setfacl by the path found here**, since sudo's secure_path may not
  # list the operator's PATH: the call below runs this file, not a lookup.
  SETFACL=$(command -v setfacl) || die "setfacl is needed to lay weaver-admin's one access entry on gate-con's part $GATE_PART, and none is on PATH"
  [[ "$SETFACL" == /* ]] || die "setfacl resolves to '$SETFACL', not an absolute path"
  # **No folder above the part carries a default access list** (weaver-admin-
  # Spec section 4): the agent's folder is made new under them, the part in
  # it, and either would inherit an entry the root program's lines refuse.
  # The look is admin's own, on each folder up to /, without following a link.
  rc=0
  look=$(python3 -c '
import errno, os, sys
p = os.path.realpath(sys.argv[1])
while True:
    try:
        os.getxattr(p, "system.posix_acl_default", follow_symlinks=False)
        print(p)
        sys.exit(1)
    except OSError as e:
        if e.errno not in (errno.ENODATA, errno.EOPNOTSUPP, errno.ENOENT):
            print(p)
            sys.exit(2)
    if p == "/":
        break
    p = os.path.dirname(p)
' "$(dirname -- "$ETC_FOLDER")" 2>/dev/null) || rc=$?
  case $rc in
    0) ;;
    1) die "$look carries a default access list, which gate-con's part $GATE_PART would inherit and the root program's gate lines refuse; remove the default entry from it, then rerun" ;;
    *) die "whether $look carries a default access list cannot be read" ;;
  esac
fi
refuse_python_install "$PREFIX" "$(dirname -- "$WORKER_BINARY")"
# **What the elected tools need stands before anything is made**: the stack
# keys admin's inventory requires where `tool-set` elects the tool
# (weaver-admin-Spec section 9), and the files they lead to, the shell's applet
# list and, for run_python alone, the interpreter and its tree's manifest among
# them. Each file is a regular one,
# no link, held closed by admin's rule. The record names the interpreter
# whether or not its tree was laid, since the tree is laid apart, and a file
# missing here would otherwise be met by the closing validate, after the agent
# was admitted. What the files hold is admin's to judge there.
# A path is printed as it stands, or escaped where a line break or a space in
# a folder's name could break the refusal's line.
shown() { printf '%q' "$1"; }
tool_file() { # tool_file WHAT PATH: refuses where PATH is not such a file
  local bad
  [ -f "$2" ] && [ ! -L "$2" ] \
    || die "--tools names ${TOOL_SET[*]}, and $1 $(shown "$2") is not a regular file on this box, so admin would refuse the agent at validate: install it, then rerun"
  bad=$(held_closed "$2") \
    || die "--tools names ${TOOL_SET[*]}, and $1 $(shown "$2") is not held closed by root at $(shown "$bad"), so admin would refuse the agent at validate"
}
TOOL_KEYS=()
! named_in sh "${TOOL_SET[@]}" || TOOL_KEYS+=(shell-binary)
[ "${#SHELL_CON_ELECTED[@]}" -eq 0 ] || TOOL_KEYS+=(shell-con-binary)
! named_in run_python "${TOOL_SET[@]}" || TOOL_KEYS+=(python-interpreter)
for key in "${TOOL_KEYS[@]}"; do
  value=$(stack_key "$key" optional) || exit 1
  [ -n "$value" ] || die "--tools names ${TOOL_SET[*]}, and the stack record $STACK names no $key, so admin would refuse the agent at validate: bootstrap-stack.sh and update-stack.sh write it"
  tool_file "the stack record's $key" "$value"
  case $key in
    shell-binary) tool_file "the shell's applet list" "$value.applets" ;;
    # **Beneath the binary's canonical prefix, as admin reads it**
    # (weaver-admin-Spec section 9): a folder on the record's path may be a
    # link, and the manifest beside the link is not the one admin judges. The
    # interpreter is the one beneath that same prefix, or admin refuses it.
    shell-con-binary)
      shell_con_at=$(realpath -e -- "$value") || die "the stack record's shell-con-binary $(shown "$value") does not resolve"
      shell_con_prefix=$(dirname -- "$(dirname -- "$shell_con_at")")
      ! named_in run_python "${TOOL_SET[@]}" \
        || tool_file "shell-con's interpreter tree's manifest" "$shell_con_prefix/lib/weaver-shell-con-python.manifest" ;;
    python-interpreter)
      interpreter_at=$(realpath -e -- "$value") || die "the stack record's python-interpreter $(shown "$value") does not resolve"
      [ "$shell_con_at" = "$shell_con_prefix/bin/weaver-shell-con" ] && [ "$interpreter_at" = "$shell_con_prefix/lib/weaver-shell-con-python/bin/python3.10" ] \
        || die "--tools names ${TOOL_SET[*]}, and the stack record's python-interpreter $(shown "$interpreter_at") is not lib/weaver-shell-con-python/bin/python3.10 beneath the prefix that holds its shell-con-binary $(shown "$shell_con_at") as bin/weaver-shell-con, so admin would refuse the agent at validate" ;;
  esac
done
# **The rule names the program sudo runs as root, so it is judged first**: the
# installed weaver-admin, by its canonical path, held closed by admin's rule.
ADMIN_BINARY=$(realpath -e -- "$PREFIX/bin/weaver-admin" 2>/dev/null) || die "no weaver-admin at $PREFIX/bin/weaver-admin"
bad=$(held_closed "$ADMIN_BINARY") || die "weaver-admin at $ADMIN_BINARY is not held closed by root at $bad, so no sudo rule names it"
# **python3 judges the box from here on**: the agent-directory's access list
# below and the declaration's parse. **No loop is laid** (the operator's
# ruling of 2026-12-08): an agent is admitted with none, and the operator
# builds its first in Weaver Web, which lays it through `install-loop`.
refusal=$(selinux_tools_refusal)
[ -z "$refusal" ] || die "$refusal"
command -v python3 >/dev/null || die "python3 is not on PATH, and this script judges the box and the declaration with it"
# **The stack's file names are judged as admin judges them, before anything is
# provisioned.** Admin keys the load record's stack by file name, and
# weaver-admin's `stack::judge_names` refuses every verb on a root where the
# worker, the state member (`weaver-state`), the gate and the SPU do not have
# four distinct names. An `--spu` named like any of them would otherwise be
# provisioned whole and then unusable, and this creation-only script cannot
# repair it.
judge_names() {
  local -a roles=("the worker" "the state member" "the gate" "the SPU")
  local -a names=("$(basename -- "$(stack_key worker-binary required)")" "weaver-state"
                  "$(basename -- "$(stack_key gate-binary required)")" "$(basename -- "$SPU_BINARY")")
  local i j
  for ((i = 0; i < 4; i++)); do
    for ((j = i + 1; j < 4; j++)); do
      [ "${names[i]}" = "${names[j]}" ] && die "${roles[i]} and ${roles[j]} share the file name ${names[i]}, which admin keys the stack by and refuses every verb on"
    done
  done
  return 0
}
judge_names || exit 1
# **The territory stands under a root-owned base, reached by group and never by
# access entries** (operator's ruling of 2026-10-02, #28). The base is the stack
# record's `agent-directory`, which bootstrap-stack.sh makes root 0755: it must
# stand, be held closed by admin's rule, and let no other principal make a name
# in it, since the agent's folder is a new name there (#578). Each territory is root-owned,
# grouped to the state group, 0710: the state group passes and none lists, the
# agent's own uid passes not, and the files' own modes are the wall beneath
# (the operator's ruling of 2026-10-08 on #1). No ACL is asked of the
# filesystem, so a box whose datasets carry none deploys as any other.
[ -d "$AGENT_DIR" ] || die "the stack record's agent-directory $AGENT_DIR does not stand: bootstrap-stack.sh makes it, root 0755"
bad=$(creatable_in "$AGENT_DIR") || die "the stack record's agent-directory $AGENT_DIR is not a root-held base no other principal can make a name in ($bad)"
# **The territory's path is canonical** (the #94 survey's S23): admin judges
# the territory the root names, every directory above it held closed, so the
# base's own path is resolved before it is written.
AGENT_DIR=$(realpath -e -- "$AGENT_DIR") || die "the stack record's agent-directory $AGENT_DIR does not resolve"
# **A base whose inheritance would make a territory admin refuses is refused
# here, before anything is made** (#99 area 2 review, K4): a territory made in
# a setgid base comes out setgid, and one made in a base carrying a default
# access entry carries it, and admin refuses either at every verb (exact
# mode 0710, no access entry), which the wall step below does not see. The
# look is admin's own: either POSIX ACL attribute present, read without
# following a link; a look that cannot answer refuses.
read -r base_mode < <(stat -c '%a' -- "$AGENT_DIR" 2>/dev/null) || die "cannot read the mode of the agent-directory $AGENT_DIR"
(( 8#$base_mode & 8#2000 )) && die "the stack record's agent-directory $AGENT_DIR is setgid (mode $base_mode), so a territory made in it would be setgid, which admin refuses; clear its setgid bit, then rerun"
rc=0
python3 -c '
import errno, os, sys
try:
    os.getxattr(sys.argv[1], "system.posix_acl_default", follow_symlinks=False)
except OSError as e:
    sys.exit(1 if e.errno in (errno.ENODATA, errno.EOPNOTSUPP) else 2)
' "$AGENT_DIR" || rc=$?
case $rc in
  0) die "the stack record's agent-directory $AGENT_DIR carries a default access entry, which a territory made in it would inherit and admin refuses; remove the default entry from it, then rerun" ;;
  1) ;;
  *) die "whether the agent-directory $AGENT_DIR carries a default access entry cannot be read" ;;
esac
# **standing_agent_holding DIR: the standing agent DIR lies in, if any** (#606,
# the Planner's ruling of 2026-11-17). An agent made there would sit inside
# another agent's folder, territory or home, which decommission.sh refuses to
# archive or purge, since what holds a base is never taken whole while the
# accounts would go. **It sees the agents whose roots stand under this admin
# base**, each naming its territory by its `territory` key, 0644 under a root
# 0755, so this uid reads it in either mode. A root with no key is skipped, as
# decommission.sh skips it. **The places of a standing agent** are its
# territory, its folder and its account's home, each canonical. Its folder is
# named as decommission.sh's folder_bases names it, by a key naming
# `<X>/<agent>/weaver-<agent>` or a home at `<X>/<agent>/home`, each read
# lexically, so a folder whose territory is gone is still seen. In the layout
# before #578 the key's directory is the base itself, which is never one. It
# prints "agent <name>'s <place> <path>" and answers 0 when DIR is one of them
# or lies under one, and answers 1 when it lies in none. It prints the path and
# answers 2 when the admin base stands and cannot be listed or searched, a root
# cannot be searched, or a key that stands cannot be read, since which agents
# stand, or where one stands, cannot be told. A place that does not resolve
# holds nothing that stands.
standing_agent_holding() {
  local dir=$1 root agent key t f h v label place
  if [ -d "$ADMIN_BASE" ] && { [ ! -r "$ADMIN_BASE" ] || [ ! -x "$ADMIN_BASE" ]; }; then
    printf '%s' "$ADMIN_BASE"
    return 2
  fi
  for root in "$ADMIN_BASE"/*/; do
    root=${root%/}
    [ -d "$root" ] && [ ! -L "$root" ] || continue
    if [ ! -x "$root" ]; then printf '%s' "$root"; return 2; fi
    [ -e "$root/territory" ] || [ -L "$root/territory" ] || continue
    agent=${root##*/}
    key=$(cat -- "$root/territory" 2>/dev/null) || { printf '%s' "$root/territory"; return 2; }
    key=${key%%$'\n'*}
    h=$(getent passwd "weaver-$agent" 2>/dev/null | cut -d: -f6) || h=
    local -a places=() named=()
    if t=$(realpath -e -- "$key" 2>/dev/null); then places+=("territory|$t"); fi
    case $key in /*) v=$(realpath -ms -- "$key"); [ "${v##*/}" != "weaver-$agent" ] || named+=("${v%/*}") ;; esac
    case $h in /*) v=$(realpath -ms -- "$h"); [ "${v##*/}" != home ] || named+=("${v%/*}") ;; esac
    for f in "${named[@]}"; do
      if [ "${f##*/}" = "$agent" ] && f=$(realpath -e -- "$f" 2>/dev/null); then places+=("folder|$f"); fi
    done
    if [ -n "$h" ] && h=$(realpath -e -- "$h" 2>/dev/null); then places+=("home|$h"); fi
    for place in "${places[@]}"; do
      label=${place%%|*} place=${place#*|}
      case "$dir" in "$place" | "$place"/*) printf "agent %s's %s %s" "$agent" "$label" "$place"; return 0 ;; esac
    done
  done
  return 1
}
rc=0
held=$(standing_agent_holding "$AGENT_DIR") || rc=$?
case $rc in
  0) die "the stack record's agent-directory $AGENT_DIR lies in $held, so an agent made there would sit inside another agent, which decommission.sh refuses to archive or purge (#606). Set the record's agent-directory back to the base the agents were made in, then rerun" ;;
  1) ;;
  *) die "$held cannot be read, so whether the agent-directory $AGENT_DIR lies inside a standing agent cannot be told. Read it by hand, then rerun" ;;
esac
# **The agent's folder holds its territory and its home side by side** (the
# operator's ruling of 2026-11-16 on the layout, #578). `HOME_DIR` is the
# territory, a name older than the agent's home, which is `AGENT_HOME`.
AGENT_FOLDER="$AGENT_DIR/$NAME"
HOME_DIR="$AGENT_FOLDER/$AGENT_USER"
AGENT_HOME="$AGENT_FOLDER/home"
STATE_DIR="$HOME_DIR/state"
# **shell-con's store stands beside the state room** (weaver-admin-Spec
# section 9, weaver-gate-shell-con-contract section 6), never beneath it.
SHELL_CON_STORE="$HOME_DIR/shell-con"
# **The declaration, the draft and the save points stand in the territory**
# (the operator's ruling of 2026-10-07 on #1), which is refused below where it
# already stands, so no declaration is ever written over.
DECLARATION="$HOME_DIR/agent.toml"
PROMPT="$HOME_DIR/system-prompt.md"
SAVE_POINTS="$HOME_DIR/save-points"
# **The home's cap is an ext4 project quota** (the operator's ruling of
# 2026-11-16, #585). The cap bounds the agent's own writes in its home, so they
# cannot take the space or the inodes the save points and the state room need
# on the same drive: it bounds the space and the count of files. The home
# takes its own project, the agent's uid, with the inherit flag, so what is
# made in it counts against the cap. **The shell the gate runs for the agent
# refuses the attribute changes chattr makes** (`weaver-gate-Spec` section
# 8.1, #587), so no command the agent runs moves its files out of the
# project. Checked here, before anything is made: the tools, and a base on
# ext4 mounted with project quotas, which the box's setup lays out (formatted
# with project quotas and mounted prjquota).
if [ -n "${HOME_QUOTA+given}" ]; then
  for tool in chattr setquota repquota findmnt; do
    command -v "$tool" >/dev/null \
      || die "--home-quota needs $tool on PATH: chattr is e2fsprogs', setquota and repquota the quota tools', findmnt util-linux's"
  done
  QUOTA_FSTYPE=$(findmnt -n -o FSTYPE --target "$AGENT_DIR") || die "the filesystem under $AGENT_DIR cannot be read"
  QUOTA_OPTIONS=$(findmnt -n -o OPTIONS --target "$AGENT_DIR") || die "the mount options under $AGENT_DIR cannot be read"
  QUOTA_MOUNT=$(findmnt -n -o TARGET --target "$AGENT_DIR") || die "the mount point under $AGENT_DIR cannot be read"
  [ "$QUOTA_FSTYPE" = ext4 ] \
    || die "--home-quota caps the home with an ext4 project quota, and $AGENT_DIR is on $QUOTA_FSTYPE"
  [[ ",$QUOTA_OPTIONS," == *,prjquota,* ]] \
    || die "--home-quota needs $QUOTA_MOUNT mounted with project quotas (prjquota), and it is mounted $QUOTA_OPTIONS: the drive is formatted with project quotas and mounted prjquota"
fi
# **What the agent waits for at each load** (weaver-admin-Spec-vm-environment
# section 1), written into its root's `required-at-load`, so a load made before
# a disk is up refuses `not_ready`. The list follows what this machine is, not
# what happens to be mounted now: a list taken from the mounts of the moment
# would leave out the disk that is late. On an appliance, which the image's
# record marks, it names both disks always, and one that is away now stops the
# run here. Elsewhere it is written empty, which asks for nothing. The driver
# and the cards are asked from the declaration's devices and are not listed.
REQUIRED_AT_LOAD=()
if [ -f "$APPLIANCE_RECORD" ]; then
  command -v findmnt >/dev/null \
    || die "findmnt (util-linux's) is needed to see the appliance's disks, and none is on PATH"
  # **A disk of its own is another device than the system disk's**, never
  # merely another mount: a btrfs subvolume, as the image's `/var` is one, is
  # mounted at every start and guards nothing. `-v` leaves the subvolume out
  # of the source.
  SYSTEM_DISK=$(findmnt -vn -o SOURCE --target /) || die "the disk under / cannot be read"
  MODELS_DISK=$(findmnt -vn -o SOURCE -M "$MODELS_ROOT") || MODELS_DISK=$SYSTEM_DISK
  [ "$MODELS_DISK" != "$SYSTEM_DISK" ] \
    || die "no disk of its own is mounted at the models folder $MODELS_ROOT, so the agent could not load on this appliance: mount the models disk there and run this again"
  STATE_DISK=$(findmnt -vn -o SOURCE --target "$AGENT_DIR") || die "the disk under $AGENT_DIR cannot be read"
  [ "$STATE_DISK" != "$SYSTEM_DISK" ] \
    || die "the agents' folder $AGENT_DIR lies on the system disk, and on this appliance it goes on the state disk: mount the state disk, write its folder (/mnt/weaver/state, where setup mounts it) into $STACK/agent-directory, and run this again"
  STATE_MOUNT=$(findmnt -n -o TARGET --target "$AGENT_DIR") || die "the mount point under $AGENT_DIR cannot be read"
  REQUIRED_AT_LOAD=("models_disk $MODELS_ROOT" "state_disk $STATE_MOUNT")
fi

# **account_line NAME: the account's passwd line, or nothing where it is
# absent**; a lookup that cannot answer refuses rather than reading as absence.
account_line() {
  local line rc=0
  line=$(getent passwd "$1") || rc=$?
  case $rc in
    0) printf '%s' "$line" ;;
    2) ;;
    *) die "cannot read account $1" ;;
  esac
}
# **uid_in LINE: the uid a passwd line carries**, refused where it is not a
# number.
uid_in() {
  local uid
  IFS=: read -r _ _ uid _ <<<"$1"
  [[ "$uid" =~ ^[0-9]+$ ]] || die "an account carries no numeric uid: $1"
  printf '%s' "$uid"
}
# **The box's three accounts as they stand now**, read at the top level so a
# lookup that refuses ends the run rather than a command substitution alone.
GATECON_LINE=$(account_line "$GATECON_USER") || exit 1
ADMINCON_LINE=$(account_line "$ADMINCON_USER") || exit 1
ADMIN_LINE=$(account_line "$ADMIN_USER") || exit 1
# **The access rule names the box's gate-con account alone**
# (weaver-gate-world-contract section 1). Where the account stands its uid is
# known now. Where it does not, it is laid at --apply and the declaration is
# rendered again with the uid it takes, the parse check below having read a
# placeholder that is never written.
GATECON_UID=""
[ -z "$GATECON_LINE" ] || { GATECON_UID=$(uid_in "$GATECON_LINE") || exit 1; }
GATECON_UID_SHOWN=${GATECON_UID:-"the uid $GATECON_USER takes when --apply lays it"}

# **The declaration is rendered once, here, and parse-checked before anything
# is provisioned**, so a value that breaks it refuses before an account or a
# database exists rather than after. The check is TOML syntax through
# python3's tomllib, which reads TOML 1.0 before Python 3.15 and 1.1 from it.
# This script writes the 1.0 grammar, per weaver-types-Spec section 2, which
# every reader in the suite takes: the schema is admin's to judge, and its
# validate also judges the boundary this script provisions, so it can only pass
# once the script has run, which is why the closing step asks for it.
# The format is TOML, per weaver-types-Spec section 2: the top-level keys come
# first and each section is its own table after them, since TOML reads a bare
# key after a table header as that table's.
# The adapter table, written only when declared: an absent adapter is an
# omitted table (ADP-1), never an empty one.
ADAPTER_TABLE=""
if [ "$ADAPTER_GIVEN" -eq 4 ]; then
  ADAPTER_TABLE="

[spu-instruction.decoder.model-binding.adapter]
artifact = \"$ADAPTER\"
sha256 = \"$ADAPTER_SHA256\"
base-blake3 = \"$BASE_BLAKE3\"
scale = $ADAPTER_SCALE"
fi
render_declaration() {
cat <<TOML
session = "$SESSION"
tool-set = [$TOOL_SET_TOML]
# **A serving binding carries a gate instruction and the inventory refuses it
# absent.** An unstated binding-kind resolves to serving, so both are written
# rather than left to a default a reader cannot see.
binding-kind = "serving"$TURN_CONTEXT_LINE

# **No identity here**, per weaver-types-Spec section 2 on the ruling of
# 2026-10-06: the system prompt is state, entered through admin's install-state verb
# from the draft beside this file.
[spu-instruction.decoder]
residual-readout-election = false
surprisal-election = true
tunable-values = { context-capacity = $CONTEXT_CAPACITY, max-tokens-per-turn = $MAX_TOKENS_PER_TURN, seed = 451234785645, temperature = 0.7, top-k = 40, top-p = 0.95, repetition-penalty = 1.1, repetition-window = 64 }

[spu-instruction.decoder.model-binding]
artifact = "$ARTIFACT"
devices = [$DEVICES_TOML]
sha256 = $SHA256_TOML
file-type = "$FILE_TYPE"$ADAPTER_TABLE

[gate-instruction.access-rule]
allowed-uids = [${GATECON_UID:-65534}]
allowed-gids = []
denied-uids = []

# **The engine is a member of the binding**, per weaver-state-PRD section 4:
# declared here, changing only across the load boundary, and named on the load
# event like every fact that decides a record.
[state-store]
engine = "$ENGINE"
TOML
}
DECLARATION_TEXT=$(render_declaration)
# **The draft's bytes are what `install-state` enters**, so the file ends in
# the newline an editor would write, and the text is the one this script wrote
# into every declaration before 2026-10-06.
PROMPT_TEXT='You are a careful assistant. Answer from what you know, say
plainly when you do not know, and keep answers as short as the
question allows.
'
command -v python3 >/dev/null || die "python3 is not on PATH, and the declaration is parse-checked with its tomllib before anything is made"
printf '%s\n' "$DECLARATION_TEXT" | python3 -c 'import sys, tomllib; tomllib.loads(sys.stdin.read())' 2>/dev/null \
  || die "the rendered declaration does not parse as TOML, so nothing was made. Check --session and --artifact"
# Plan and apply interpret the same configuration. Only the read identity
# differs. Validate all arguments above before asking for a sudo credential.
if [ "$APPLY" -eq 1 ] && [ "$ROOT_OPERATOR" -eq 0 ]; then
  # **The credential is taken without a password where sudo grants one** (the
  # clone proof, 2026-12-01): an account holding NOPASSWD beside a password
  # rule is asked a password by `sudo -v` while every `sudo -n <command>` runs,
  # so `sudo -n true` is tried first.
  { sudo -n true 2>/dev/null || sudo -v; } || die "--apply needs sudo"
fi
# **root CMD...: a root step** (#576): `sudo CMD...` where the operator runs
# this script, and the command itself where root does. `root -n CMD...` is
# `sudo -n CMD...` in the operator's mode.
root() {
  if [ "$ROOT_OPERATOR" -eq 1 ]; then
    [ "$1" != -n ] || shift
    "$@"
  else
    sudo "$@"
  fi
}
# as_account and DROP_PATH: every drop to another account (#590), as root by
# runuser or as the operator by sudo, by ROOT_OPERATOR.
source "$(dirname "${BASH_SOURCE[0]}")/account-drop.sh"
if [ "$ROOT_OPERATOR" -eq 1 ]; then
  DROP="runuser"
  DROP_NEEDS="runuser must run commands as the agent's accounts"
else
  DROP="sudo"
  DROP_NEEDS="the operator's sudo must run commands as the agent's accounts, (ALL) and not (root) alone"
fi
read_as_owner() {
  if [ "$APPLY" -eq 1 ]; then root -n "$@"; else "$@"; fi
}
# Preserve test false separately from a failed privileged invocation. A sudo
# failure also returns 1, so using `sudo test ...` as a boolean loses its cause.
path_answer() {
  read_as_owner sh -c '
    if test "$1" "$2" || { [ "$1" = -e ] && test -L "$2"; }; then
      printf yes
    else
      printf no
    fi
  ' sh "$1" "$2" || die "cannot inspect $2"
}
require_path() {
  local answer
  answer=$(path_answer "$1" "$2") || exit 1
  [ "$answer" = yes ] || die "$3: $2"
}
refuse_existing() {
  local answer
  answer=$(path_answer -e "$1") || exit 1
  [ "$answer" = no ] || die "$2 already exists: $1"
}
# **allows ACCOUNT FLAG PATH: whether ACCOUNT passes FLAG on PATH, as the
# kernel answers for that account** (#577). The look is the shell's own `[`,
# a builtin of dash and of bash alike, and never the external `test`: on the
# by-hand appliance walk of 2026-11-16 that `test` was uutils', whose `-r`
# ignored supplementary groups, so a positive check refused wrongly and a
# negative one could pass wrongly where the access came through a group. 0 is
# yes and 1 is no. **A drop that sudo itself refuses is neither**: it refuses
# here naming sudo, so a refused drop is never read as a wall closed or open,
# as `path_answer` keeps a failed privileged call apart from a false test.
allows() {
  local said
  said=$(as_account "$1" sh -c 'if [ "$1" "$2" ]; then printf yes; else printf no; fi' sh "$2" "$3") \
    || die "$DROP would not run a look as $1 at $3, so the wall is unchecked: $DROP_NEEDS"
  case $said in
    yes) return 0 ;;
    no) return 1 ;;
    *) die "the look as $1 at $3 answered '$said', not yes or no, so the wall is unchecked" ;;
  esac
}

# **The box's connector accounts are judged by their shape, not only their
# name** (weaver-admin-Spec section 4): a standing account of the name is
# adopted only where it is the account this script would lay.
UID_MIN=$(awk '$1 == "UID_MIN" { v = $2 } END { print v }' /etc/login.defs 2>/dev/null || true)
[[ "$UID_MIN" =~ ^[0-9]+$ ]] || UID_MIN=1000
# agent_name_ok N: N is a name admin's name check admits (weaver-admin-Spec
# section 4): ASCII letters, digits, `-` and `_`, no reserved suffix (`-gate`
# among them, the gate's door group, and `-shellcon`, shell-con's account), not
# a box account's name, not beginning admin, and not stack.
agent_name_ok() {
  [[ "$1" =~ ^[A-Za-z0-9_-]+$ ]] || return 1
  case "$1" in
    *-state|*-trace|*-relay|*-admin|*-admincon|*-gate|*-shellcon|gatecon|admincon|pair|admin*|stack) return 1 ;;
  esac
  return 0
}
# door_crossings NAME: each group NAME holds outside what the box's account
# NAME may hold, space-separated, or nothing. **Each account is judged by an
# allow-list, inside the weaver- namespace and outside it alike**, so a group
# such as wheel, sudo, disk or docker refuses as a weaver- group would:
# - weaver-admin may hold its own group and agents' state and access groups,
#   weaver-<n>-state and weaver-<n>-admin, and nothing else;
# - weaver-admincon may hold its own group and nothing else;
# - weaver-gatecon may hold its own group and agents' gate groups,
#   weaver-<n>-gate, and nothing else: an agent's own group, weaver-<n>,
#   refuses.
# <n> is a name agent_name_ok admits, which refuses every suffix, so a
# trace, relay, state, access, gate, shell-con or per-agent connector group is never
# read as another.
door_crossings() {
  local held g n crossed=""
  held=$(id -Gn "$1") || die "cannot read the groups of $1"
  for g in $held; do
    n=""
    case "$1:$g" in
      "$1:$1") continue ;;
      "$ADMIN_USER:"weaver-*-state) n=${g#weaver-}; n=${n%-state} ;;
      "$ADMIN_USER:"weaver-*-admin) n=${g#weaver-}; n=${n%-admin} ;;
      "$GATECON_USER:"weaver-*-gate) n=${g#weaver-}; n=${n%-gate} ;;
    esac
    [ -n "$n" ] && agent_name_ok "$n" && continue
    crossed="$crossed $g"
  done
  printf '%s' "${crossed# }"
}
# judge_box_account NAME: refuses by name where the standing account NAME is
# not a system account with no login shell, no home and a primary group of
# its own that no other account shares, or where it holds a group reaching
# the other account's door.
judge_box_account() {
  local name=$1 line uid gid home shell home_stands group_line gname members sharers crossed
  line=$(account_line "$name") || exit 1
  [ -n "$line" ] || die "the account $name does not stand"
  IFS=: read -r _ _ uid gid _ home shell <<<"$line"
  [[ "$uid" =~ ^[0-9]+$ ]] && [ "$uid" -lt "$UID_MIN" ] \
    || die "the account $name stands with uid $uid, not a system account (below UID_MIN $UID_MIN), so it is not adopted as the box's account"
  [ "$uid" -gt 0 ] || die "the account $name stands with uid 0, root's, so it is not adopted as the box's account"
  case "$shell" in
    /usr/sbin/nologin|/sbin/nologin|/usr/bin/nologin|/bin/false|/usr/bin/false) ;;
    *) die "the account $name stands with the login shell '$shell', so it is not adopted as the box's account" ;;
  esac
  home_stands=$(path_answer -e "$home") || exit 1
  [ "$home_stands" = no ] \
    || die "the account $name stands with a home at $home, so it is not adopted as the box's account"
  group_line=$(getent group "$gid") || die "the account $name's primary group $gid does not resolve"
  IFS=: read -r gname _ _ members <<<"$group_line"
  # **Its own is by name** (CodeRabbit on #533): a group no one else holds can
  # still be an agent's, such as weaver-<n>-admin, which the allow-list below
  # admits, and that agent's take-down could then not remove it.
  [ "$gname" = "$name" ] \
    || die "the account $name's primary group is $gname, not its own group $name, so it is not adopted as the box's account"
  [ -z "$members" ] || [ "$members" = "$name" ] \
    || die "the account $name's primary group $gname is shared with $members, so it is not adopted as the box's account"
  sharers=$(getent passwd | awk -F: -v g="$gid" -v n="$name" '$4 == g && $1 != n { printf "%s ", $1 }')
  [ -z "$sharers" ] \
    || die "the account $name's primary group $gname is the primary group of ${sharers% } too, so it is not adopted as the box's account"
  crossed=$(door_crossings "$name") || exit 1
  [ -z "$crossed" ] \
    || die "the account $name holds $crossed, outside what the box's account may hold (weaver-admin-Spec section 2), so it is not adopted as the box's account"
}
require_path -d "$ADMIN_BASE" "the admin base is missing or not a directory (bootstrap-stack.sh makes it)"
require_path -x "$ADMIN_BASE" "the admin base cannot be traversed"
# **The base is judged as admin judges every directory above a root**, before
# anything is provisioned: admin refuses every verb on a root whose base or any
# directory above it another principal could write, so a base under a home
# directory would be provisioned whole and then unusable (Codex on #45).
bad=$(held_closed "$ADMIN_BASE") || die "the admin base $ADMIN_BASE is not held closed by root at $bad, so admin would refuse every verb on the agent"
# The stage and the root are new names in the base, and the log directory is a
# new name in the record's log-directory, so neither may let another principal
# claim the name first.
bad=$(creatable_in "$ADMIN_BASE") || die "the admin base $ADMIN_BASE lets another principal make names in it ($bad), so the stage could be claimed first"
# **The agent's own folder is a new name in the base's parent** (weaver-admin-Spec
# section 4), so the parent is judged as the base is: a principal that could
# make the name first would have root's `install -d` take its folder.
bad=$(creatable_in "$(dirname -- "$ADMIN_BASE")") || die "the admin base's parent $(dirname -- "$ADMIN_BASE") lets another principal make names in it ($bad), so the agent's folder $ETC_FOLDER could be claimed first"
[ "$ADMIN_BASE" = /etc/weaver/admin ] || printf '   WARNING: the admin base is %s, and weaver-admin-service and the sudo rule it runs read only /etc/weaver/admin, so no connector can drive this agent: drive it as root with WEAVER_ADMIN_CONFIG set\n' "$ADMIN_BASE"

# **Whose identity the store admits is settled and derived.** The charter has
# the member hold a uid of its own and dial the store under it, and as of
# 2026-09-15 the code does: the account is the one this script makes, so the
# identity map, the territory's owner and the spawn's uid are one fact rather
# than three the operator keeps agreeing.

# **Which box account is laid and which is judged**, said in the plan: one
# that stands is judged in the checks below before anything is made.
box_account_plan() { # box_account_plan LINE: the account's passwd line as read above
  if [ -n "$1" ]; then
    printf 'found standing: judged below (system uid, no login shell, no home, its own primary group, no group reaching the other door)'
  else
    printf 'absent: laid at --apply (system, nologin, no home, its own group)'
  fi
}
say "plan for agent '$NAME'"
plan "agent account   $AGENT_USER      (system, nologin, the worker's uid)"
plan "member account  $MEMBER_USER     (system, nologin, owns the state room, passes the territory by its own group $STATE_GROUP)"
if [ "$SHELL_CON" -eq 1 ]; then
  plan "shell-con account  $SHELL_CON_USER    (--shell-con: system, nologin, its own group, owns shell-con's store, in no group of the agent's)"
else
  plan "shell-con          none: no --shell-con, so no shell-con account or store; a declaration that elects run_python or write_file refuses at load"
fi
plan "access group    $ACCESS_GROUP    (system group: the territory's files', reads and never writes)"
plan "gate group      $GATE_GROUP     (system group: the gate's door's, which gate-con holds and the agent does not)"
plan "gate-con        $GATECON_USER  the box's, $(box_account_plan "$GATECON_LINE")"
plan "                joins $GATE_GROUP, the gate's door's group: the one caller the access rule names, never $AGENT_USER"
plan "admin-con       $ADMINCON_USER  the box's, $(box_account_plan "$ADMINCON_LINE")"
plan "                joins no group of $NAME's: it asks weaver-admin-service on its socket"
plan "weaver-admin    $ADMIN_USER     the box's, $(box_account_plan "$ADMIN_LINE")"
plan "                joins $STATE_GROUP and $ACCESS_GROUP: the service's account and the sudo rule's user"
if [ "$ROOT_OPERATOR" -eq 1 ]; then
  plan "operator        root (--root-operator), which reads everything already and joins no group"
else
  plan "operator        $OPERATOR joins groups $STATE_GROUP and $ACCESS_GROUP, never $AGENT_USER"
fi
plan "folder          $AGENT_FOLDER        root:root 0755, the territory and the home side by side"
plan "home            $AGENT_HOME        $AGENT_USER 2750, the agent's own, where its tools run"
if [ -n "${HOME_QUOTA+given}" ]; then
  plan "home quota      $AGENT_HOME        capped at $HOME_QUOTA and $HOME_QUOTA_INODES files, an ext4 project quota on $QUOTA_MOUNT, the project the agent's uid, refused if the drive already carries it"
else
  plan "home quota      none: no --home-quota, so the home is not capped"
fi
plan "territory       $HOME_DIR        root:$STATE_GROUP 0710, passage for the state group alone"
plan "state room      $STATE_DIR       $MEMBER_USER 0700, which the agent's uid cannot enter"
if [ "$SHELL_CON" -eq 1 ]; then
  plan "shell-con store    $SHELL_CON_STORE      $SHELL_CON_USER 0700, where the folder in memory is saved"
fi
plan "store           sqlite in memory, its save points in the state room"
plan "save points     $SAVE_POINTS     root:$ACCESS_GROUP 0750, the published copies and their manifest"
plan "agent root      $AGENT_ROOT      root 0755, keys 0644, copied from $STACK"
plan "agent's folder  $ETC_FOLDER      root:root 0755, laid once the agent is admitted"
plan "agent's loop    none: no loop is installed, so a serving load refuses the agent until its first loop is laid through install-loop"
if [ -n "$GATE_CON_BINARY" ]; then
  plan "gate-con part   $GATE_PART  root:$GATECON_USER 0750 with $ADMIN_USER's one r-x entry, laid after the folder; gate-con-config $GATE_CONFIG and gate-con-key $GATE_KEY, which gate-request and gate-adopt lay"
  plan "gate-con-binary $GATE_CON_BINARY"
else
  plan "gate-con part   none: the stack record names no gate-con-binary, so gate-request and gate-adopt refuse ConfigInvalid naming it"
fi
# **The template stands where systemd lists it**, in whichever of its unit
# folders the install laid it, read without privilege. The instance
# is named by the agent alone and its template watches the served base's
# folder, so an agent under another base gets no instance, as it gets no
# service step.
gate_template_stands() {
  local listed
  listed=$(systemctl list-unit-files --no-legend --plain "$GATE_PATH_TEMPLATE" 2>/dev/null) || return 1
  [[ "$listed" == "$GATE_PATH_TEMPLATE"[[:space:]]* ]]
}
gate_path_step_applies() {
  [ -n "$GATE_CON_BINARY" ] && [ "$ADMIN_BASE" = "$ADMIN_SERVED_BASE" ] && admin_systemd && gate_template_stands
}
if gate_path_step_applies; then
  plan "gate-con start  systemctl enable --now $GATE_PATH_UNIT, which waits for $GATE_CONFIG; the service starts when gate-adopt lays it"
elif [ -n "$GATE_CON_BINARY" ]; then
  plan "gate-con start  none: systemd lists no $GATE_PATH_TEMPLATE, does not manage this box, or $ADMIN_BASE is not the base the service serves; enable $GATE_PATH_UNIT once the stack's install has laid the template (deploy/update-stack.sh)"
fi
plan "spu-binary      $SPU_BINARY$( [ -n "$SPU_OVERRIDE" ] && printf '  (--spu, in place of the stack record'"'"'s)' )"
plan "operator key    $OPERATOR_UID ($OPERATOR)"
if [ "$NO_SCHEMA" -eq 1 ]; then
  plan "schema          none (--no-schema): lay one with lay-schema before a load or install-state"
else
  plan "schema          $SCHEMA_FILE, $SCHEMA_BYTES bytes, sha256 $SCHEMA_SHA256, version $SCHEMA_VERSION, origin $SCHEMA_ORIGIN$( [ "$SCHEMA_GIVEN" -eq 3 ] || printf ' (template 1, no --schema given)' ); laid by lay-schema as the run's last step"
fi
plan "models root     $MODELS_ROOT$( [ -e "$STACK/models-root" ] || printf '  (the default: the stack record names none)' ); check-model reads the artifact beneath it or $PREFIX/models"
if [ "${#REQUIRED_AT_LOAD[@]}" -eq 0 ]; then
  plan "required at load  nothing: $APPLIANCE_RECORD does not stand, so this is no appliance; the list is written empty"
else
  for required in "${REQUIRED_AT_LOAD[@]}"; do plan "required at load  $required"; done
fi
plan "access rule     allowed-uids = [$GATECON_UID_SHOWN] ($GATECON_USER alone)"
plan "declaration     $DECLARATION     root:$ACCESS_GROUP 0640, session $SESSION, artifact $ARTIFACT; edited with sudoedit"
plan "decoder         devices [$DEVICES_TOML], context-capacity $CONTEXT_CAPACITY, reply-tokens $MAX_TOKENS_PER_TURN, turn-context $TURN_CONTEXT_SHOWN"
plan "base            file-type $FILE_TYPE, ${#BASE_DIGESTS[@]} declared sha256; confirmed against the files by check-model as root"
plan "tools           $TOOLS_SHOWN"
[ "$ADAPTER_GIVEN" -eq 0 ] || plan "adapter         $ADAPTER at scale $ADAPTER_SCALE, declared sha256 $ADAPTER_SHA256 over base blake3 $BASE_BLAKE3; checked by the SPU at admission"
plan "prompt draft    $PROMPT     root:$ACCESS_GROUP 0640, a draft, entered by admin's install-state verb while the agent is unloaded (weaver-admin-Spec section 4)"
plan "logs            $HOME_DIR/admin.log and worker.log, made by admin at the first verb"
plan "sudo rule       $SUDO_RULE      $ADMIN_USER, $CONNECTOR_ROLE: $VERBS, !pam_session"
plan "store engine    $ENGINE         which the deployed member must carry"
if [ "$ADMIN_BASE" != "$ADMIN_SERVED_BASE" ]; then
  plan "admin service   left as it is: it serves $ADMIN_SERVED_BASE alone"
elif service_step_applies; then
  plan "admin service   systemctl enable weaver-admin.socket weaver-admin.service, try-restart weaver-admin.service, so a service already running takes $ADMIN_USER's groups of $NAME, then start both, and after a settle refuse unless both read active and the service restarted by systemd no time"
fi

# What must not already be there. Creation is refused rather than merged,
# because a half-made agent that looks whole is worse than an absent one.
say "checks"
for u in "$AGENT_USER" "$MEMBER_USER" "$SHELL_CON_USER" "$STRAY_RELAY_USER"; do
  if getent passwd "$u" >/dev/null; then
    [ "$u" != "$STRAY_RELAY_USER" ] \
      || die "the account $u stands, the relay of an agent laid before the trace streamed to Weaver Web: take that agent down with decommission.sh, then rerun"
    die "the account $u already exists"
  else
    account_status=$?
    [ "$account_status" -eq 2 ] || die "cannot read account $u"
  fi
done
# The groups this run makes, the access and gate groups and the same-named
# group `useradd --user-group` makes for the agent, the member and shell-con, each checked
# before anything is provisioned (Codex on #79), and the trace group of an
# agent laid before the trace streamed to Weaver Web, which this run never
# makes.
for g in "$ACCESS_GROUP" "$GATE_GROUP" "$AGENT_USER" "$MEMBER_USER" "$SHELL_CON_USER" "$STRAY_TRACE_GROUP"; do
  if getent group "$g" >/dev/null; then
    [ "$g" != "$STRAY_TRACE_GROUP" ] \
      || die "the group $g stands, the trace group of an agent laid before the trace streamed to Weaver Web: take that agent down with decommission.sh, then rerun"
    die "the group $g already exists"
  else
    group_status=$?
    [ "$group_status" -eq 2 ] || die "cannot read group $g"
  fi
done
# **A box account that is absent has no group of its name either**: apply
# lays it with its own group, which useradd refuses to make over a standing
# one, so the plan refuses here rather than stop part way.
for box_account in "$GATECON_USER" "$ADMINCON_USER" "$ADMIN_USER"; do
  case "$box_account" in
    "$GATECON_USER") [ -z "$GATECON_LINE" ] || continue ;;
    "$ADMINCON_USER") [ -z "$ADMINCON_LINE" ] || continue ;;
    *) [ -z "$ADMIN_LINE" ] || continue ;;
  esac
  if getent group "$box_account" >/dev/null; then
    die "the group $box_account stands without its account, so the box's account cannot be laid with its own group (look at it, and remove it or lay the account by hand)"
  else
    group_status=$?
    [ "$group_status" -eq 2 ] || die "cannot read group $box_account"
  fi
done
# **A box account that stands is judged before anything is made**, so a
# standing account of the right name and the wrong shape is never adopted.
[ -z "$GATECON_LINE" ] || { judge_box_account "$GATECON_USER"; printf '   %s stands, and its shape is the box'"'"'s gate-con account\n' "$GATECON_USER"; }
[ -z "$ADMINCON_LINE" ] || { judge_box_account "$ADMINCON_USER"; printf '   %s stands, and its shape is the box'"'"'s admin-con account\n' "$ADMINCON_USER"; }
[ -z "$ADMIN_LINE" ] || { judge_box_account "$ADMIN_USER"; printf '   %s stands, and its shape is the box'"'"'s weaver-admin account\n' "$ADMIN_USER"; }
# **The agent's folder refuses where it stands**, the territory and the home
# with it. A run that stops part way leaves one, root's and empty or holding a
# home, which is removed by hand once its accounts are gone.
refuse_existing "$AGENT_FOLDER" "agent folder (one a run left part way is removed by hand once its accounts are gone)"
# **An agent of the layout before #578 is refused by name and never carried
# forward** (the operator's ruling of 2026-10-08 on #1): a territory at
# `<agent-directory>/weaver-<name>/` or a home at `/home/weaver-<name>` is an
# earlier agent's, taken down by hand first, so its custodied record is never
# left orphaned beside a new agent of the same name.
refuse_existing "$AGENT_DIR/$AGENT_USER" "territory of the layout before #578 (take that agent down by deploy/HowToDeployANewAgent.md section 7)"
refuse_existing "/home/$AGENT_USER" "home of the layout before #578 (take that agent down by deploy/HowToDeployANewAgent.md section 7)"
refuse_existing "$AGENT_ROOT" "agent root"
refuse_existing "$ETC_FOLDER" "agent's folder beside the admin base (one an earlier agent of the name left is removed by hand)"
refuse_existing "$STAGE" "a partial agent root from an earlier run (remove it by hand)"
refuse_existing "$SUDO_RULE" "sudo rule"
[ -r "$ARTIFACT" ] || printf '   WARNING: the artifact is not readable from this shell: %s\n' "$ARTIFACT"
[ "$ADAPTER_GIVEN" -eq 0 ] || [ -r "$ADAPTER" ] || printf '   WARNING: the adapter is not readable from this shell: %s\n' "$ADAPTER"
[ -z "$SPU_OVERRIDE" ] || [ -x "$SPU_OVERRIDE" ] || printf '   WARNING: the --spu path is not executable from this shell: %s\n' "$SPU_OVERRIDE"
if [ "$APPLY" -eq 0 ]; then
  printf '   no collision found in accounts and paths visible to this uid\n'
  printf '   PENDING --apply: privileged collision checks\n'
  if [ "$ADMIN_BASE" = "$ADMIN_SERVED_BASE" ] && service_step_applies; then
    printf "   PENDING --apply: no agent under the base stands loaded (admin's show, as root), since the service's restart would end its run\n"
  fi
  printf '   PENDING --apply: authentication paths, the sudoers include, visudo, %s as other accounts\n' \
    "$( [ "$ROOT_OPERATOR" -eq 1 ] && printf runuser || printf "the operator's sudo" )"
  say "plan only"
  printf '   no provisioning performed; rerun with --apply to check and make it\n'
  exit 0
fi

# **The connectors' rules are held out while the service restarts** (#860), as
# update-stack.sh holds them for its install: each `weaver-<agent>` of
# /etc/sudoers.d is renamed to `.weaver-<agent>.updating`, a name that sudo does
# not read, so no load through a connector begins between the last ask for a
# loaded agent and the restart. **A load from a root shell is not held.**
#
# no_rule_held AGENTS: refuses where a held name already stands, one that a run
# killed in between never put back, since the rename would write over it.
no_rule_held() {
  local agent held stands
  for agent in $1; do
    held=/etc/sudoers.d/.weaver-$agent.updating
    stands=$(path_answer -e "$held") || exit 1
    if [ "$stands" = yes ]; then
      die "$held already stands: an earlier run of create-agent.sh or update-stack.sh held /etc/sudoers.d/weaver-$agent there and ended without putting it back. Judge it against /etc/sudoers.d/weaver-$agent, put the right one back by hand, then rerun"
    fi
  done
}
# hold_rules AGENTS: each is registered in HELD_RULES before it moves, so a run
# stopped between the two puts back the one that is held. A signal is let by
# until rules_back is done: the steps between are short and each ends by itself.
hold_rules() {
  local agent stands
  trap '' HUP INT TERM PIPE
  for agent in $1; do
    stands=$(path_answer -e "/etc/sudoers.d/weaver-$agent") || return 1
    [ "$stands" = yes ] || continue
    HELD_RULES+=("$agent")
    # A move that failed held nothing, so what stands held is another run's.
    root mv -T -- "/etc/sudoers.d/weaver-$agent" "/etc/sudoers.d/.weaver-$agent.updating" \
      || { unset 'HELD_RULES[-1]'; return 1; }
  done
}
# rules_back: every held rule to its name again, and the signals heard again. A
# rule whose name stands again is left held and named, never written over. It
# answers 0 always, since it runs before a refusal and in the exit trap.
rules_back() {
  local agent rule held stands
  for agent in "${HELD_RULES[@]}"; do
    rule=/etc/sudoers.d/weaver-$agent held=/etc/sudoers.d/.weaver-$agent.updating
    # A look that failed reads as held, so the rule is named below.
    stands=$(path_answer -e "$held") || stands=yes
    [ "$stands" = yes ] || continue
    stands=$(path_answer -e "$rule") || stands=yes
    if [ "$stands" = yes ] || ! root mv -T -- "$held" "$rule"; then
      printf 'CONNECTOR RULE NOT PUT BACK: %s is still held as %s, so no connector can drive %s. Judge the two and put the right one at the name by hand.\n' "$rule" "$held" "$agent" >&2 || :
    fi
  done
  HELD_RULES=()
  hear_signals
  return 0
}

# **No agent under the base stands loaded where the service would restart**
# (loaded_agents, deploy/admin-service.sh): the service step below restarts a
# running service so it takes this agent's groups, and a restart ends every
# run that stands. Asked under --apply alone, since `show` is asked as root,
# before anything is made, of every agent root the base holds; the plan says
# it is pending.
if [ "$ADMIN_BASE" = "$ADMIN_SERVED_BASE" ] && service_step_applies; then
  say "loaded agents, checked before anything is made"
  others=""
  for other in "$ADMIN_BASE"/*/; do
    other=${other%/}
    [ -d "$other" ] && [ ! -L "$other" ] || continue
    other=${other##*/}
    agent_name_ok "$other" || continue
    others="${others:+$others }$other"
  done
  standing=$(ADMIN_PROGRAM=$ADMIN_BINARY; loaded_agents "$others")
  [ -z "$standing" ] \
    || die "the weaver-admin service's restart at the end of this run would end every loaded run, and $standing, not unloaded: unload each, or read why its show did not answer, then rerun"
  printf '   none stands loaded under %s\n' "$ADMIN_BASE"
  no_rule_held "$others $NAME"
fi

say "sudo, checked before anything is made"
# **The sudoers include and the rendered rule are judged before any account
# stands** (#577). On the by-hand appliance walk of 2026-11-16 the box's sudo
# was sudo-rs, whose visudo refuses `Defaults:<user> !pam_session`, a line the
# rule must carry (weaver-admin-operator-contract section 2), and the refusal
# came at the rule's install, after every account, the territory and the
# staged root stood: a half-made agent. The rule is staged under a dot-name
# sudo skips, checked by visudo and removed here, and staged and checked again
# at its install below.
root -n grep -qE '^[#@]includedir[[:space:]]+/etc/sudoers\.d([[:space:]]|$)' /etc/sudoers \
  || die "/etc/sudoers does not include /etc/sudoers.d, so a rule there would never be read"
lines=""
for verb in $VERBS; do
  lines="$lines${lines:+, }$ADMIN_BINARY $verb $NAME"
done
RULE_TEXT=$(cat <<SUDOERS
# weaver-$NAME: the weaver-admin account's fixed command lines for this
# agent, which weaver-admin-service runs, per weaver-admin-Spec section 2.
# Written by deploy/create-agent.sh, $CONNECTOR_ROLE role.
Defaults:$ADMIN_USER !pam_session
$ADMIN_USER ALL=(root) NOPASSWD: $lines
SUDOERS
)
# sudo_rs_note: a sentence naming sudo-rs where it is this box's sudo, or
# nothing. `sudo --version` asks no credential of either sudo.
sudo_rs_note() {
  local version
  version=$(sudo --version 2>/dev/null) || version=""
  version=${version%%$'\n'*}
  case $version in
    sudo-rs*)
      printf " This box's sudo is %s, whose visudo refuses \`Defaults:%s !pam_session\`," "$version" "$ADMIN_USER"
      printf ' a line the rule must carry (weaver-admin-operator-contract section 2):'
      printf " make the original sudo the box's sudo, then rerun."
      ;;
  esac
}
# stage_rule: the rendered rule staged under a dot-name sudo skips, root 0440,
# and checked by visudo. Prints the stage's path, or removes it and refuses.
# The stage lives only across its write, its mode and visudo, and sudo never
# reads a name with a dot in it.
stage_rule() {
  local stage
  stage=$(root mktemp "/etc/sudoers.d/.weaver-$NAME.XXXXXX") || die "cannot stage the sudo rule in /etc/sudoers.d"
  # **Each step is checked here**: this function runs inside `$(...)`, where
  # bash clears `set -e`, so a failed write or mode would otherwise stage an
  # empty rule that visudo accepts.
  if ! printf '%s\n' "$RULE_TEXT" | root tee "$stage" >/dev/null || ! root chmod 0440 "$stage"; then
    root rm -f -- "$stage"
    die "cannot write the staged sudo rule $stage, so it was not installed"
  fi
  if ! root visudo -cqf "$stage"; then
    root rm -f -- "$stage"
    die "visudo refuses the rendered rule, so it was not installed.$(sudo_rs_note)"
  fi
  printf '%s' "$stage"
}
rule_stage=$(stage_rule) || exit 1
root rm -f -- "$rule_stage"
printf '   /etc/sudoers includes /etc/sudoers.d, and visudo accepts the rendered rule\n'
# **The operator's sudo runs commands as other accounts** (#577): the wall
# below looks as the agent's accounts, which do not stand yet, so the drop is
# asked here as `nobody`. On the walk the operator's rule named (root) alone,
# and the refusal came at the wall, after every account and the territory.
# **The drop to another account is checked before anything is made**, in
# either mode, through as_account itself: the operator's sudo as another
# account, or root's runuser, each under setsid and env,
# which an image without util-linux or a PAM stack that refuses it would leave
# failing only at the wall, after the accounts and the territory stood.
if [ "$ROOT_OPERATOR" -eq 1 ]; then
  command -v runuser >/dev/null \
    || die "runuser is not on PATH, and root mode looks as the agent's accounts through it: install util-linux's runuser"
  command -v setsid >/dev/null \
    || die "setsid is not on PATH, and root mode runs every look as the agent's accounts under it:" \
           "install util-linux's setsid"
  as_account nobody true >/dev/null 2>&1 \
    || die "runuser would not run a command as nobody, so it could not look as the agent's accounts at the wall:" \
           "$DROP_NEEDS, with env and true on $DROP_PATH and /proc mounted"
  printf '   runuser runs commands as other accounts\n'
else
  as_account nobody true >/dev/null 2>&1 \
    || die "sudo would not run a command as nobody, so it could not look as the agent's accounts at the wall:" \
           "the operator's sudo must run commands as other accounts, (ALL) and not (root) alone, with env," \
           "timeout, setsid and true on $DROP_PATH and /proc mounted"
  printf "   the operator's sudo runs commands as other accounts\n"
fi

say "accounts"
# **A run that stops once it has laid anything says what stands** (#600): a
# step that fails under set -e prints its own error alone, and a rerun is then
# refused by what the run left. So each thing this run lays is named before
# the step that lays it (`laying`) and confirmed once the step returns
# (`laid`). Any exit but success, by a refusal, a failed step or a signal,
# names what was confirmed (STANDS), the one thing in hand when the run
# stopped (MAY STAND: a useradd can make the account and fail on its home),
# and the take-down. **A signal ends the run with 128 and its number**, so
# the EXIT trap reads it as the failure it is (bash runs that trap with the
# last command's status on a fatal signal otherwise), and the note ignores the
# signals while it writes. The box's connector accounts, laid once per box,
# are the box's and are not named. **Once the agent is admitted it stands
# made** (#667's review): a run stopped after the admission, by a refusal or a
# signal, says so and that the weaver-admin service's state is not verified,
# with how to enable, restart and check it, and never asks for a take-down.
STANDING=() LAYING='' STOPPED_BY='' ADMITTED=0 ADMITTING=0
laying() { LAYING=$1; }
# **The admission is read off the disk where a signal beat its record**
# (#667's second review): bash runs a signal's trap once the rename returns,
# before ADMITTED=1, so where the rename was under way the note asks whether
# the stage is gone and the agent root stands. Both are entries of the admin
# base, which this run has already found readable and searchable, so the
# operator's own look answers, and a look that cannot be made reads as not
# admitted.
admitted_on_disk() {
  [ "$ADMITTING" -eq 1 ] && [ -x "$ADMIN_BASE" ] && [ ! -e "$STAGE" ] && [ ! -L "$STAGE" ] \
    && [ -d "$AGENT_ROOT" ] && [ ! -L "$AGENT_ROOT" ]
}
laid() { STANDING+=("${1:-$LAYING}"); LAYING=''; }
# **The schema is laid last** (below), so from the admission until that step
# every stop leaves the agent with none, and says so: SCHEMA_PENDING is 1
# from the admission where a schema is to be laid, and 0 once it is.
SCHEMA_PENDING=0
SCHEMA_RECOVERY=""
standing_note() {
  local said how=''
  trap '' HUP INT TERM PIPE
  [ ${#STANDING[@]} -gt 0 ] || [ -n "$LAYING" ] || return 0
  [ -z "$STOPPED_BY" ] || how=" on SIG$STOPPED_BY"
  if [ "$ADMITTED" -eq 0 ] && admitted_on_disk; then
    ADMITTED=1 LAYING=''
  fi
  printf '\n' >&2
  if [ "$ADMITTED" -eq 1 ]; then
    printf 'STANDS MADE: %s was admitted at %s before this run stopped%s, and needs no take-down.\n' "$NAME" "$AGENT_ROOT" "$how" >&2
    [ -z "$LAYING" ] || printf 'MAY STAND: %s, which this run was laying when it stopped.\n' "$LAYING" >&2
    [ "$SCHEMA_PENDING" -eq 0 ] || printf 'NO SCHEMA: this run stopped before its last step laid %s, so every validate, load, restore and install-state refuses naming state-schema until it is laid with the lay-schema verb as root (deploy/HowToDeployANewAgent.md section 4).\n' "$SCHEMA_FILE" >&2
    if service_step_applies; then
      printf 'The weaver-admin service'"'"'s state is not verified. As root, run systemctl enable weaver-admin.socket weaver-admin.service, then, %s systemctl restart weaver-admin.socket weaver-admin.service, then systemctl is-active weaver-admin.socket weaver-admin.service, which must print active twice.\n' "once every agent under $ADMIN_BASE is unloaded (a restart ends every run that stands, and each one's show must answer unloaded)," >&2
    fi
    return 0
  fi
  if [ ${#STANDING[@]} -gt 0 ]; then
    said=$(printf '%s, ' "${STANDING[@]}")
    printf 'STANDS: this run stopped%s after it laid %s.\n' "$how" "${said%, }" >&2
  fi
  [ -z "$LAYING" ] || printf 'MAY STAND: %s, which this run was laying when it stopped%s.\n' "$LAYING" "$how" >&2
  printf 'Take %s down by deploy/HowToDeployANewAgent.md section 7 before creating it again.\n' "$NAME" >&2
}
HELD_RULES=()   # the agents whose connector rule this run holds out (hold_rules)
trap 'rc=$?; [ ${#HELD_RULES[@]} -eq 0 ] || rules_back; [ "$rc" -eq 0 ] || standing_note' EXIT
hear_signals() {
  local sig
  for sig in HUP INT TERM PIPE; do
    trap "STOPPED_BY=$sig; exit $((128 + $(kill -l "$sig")))" "$sig"
  done
}
hear_signals
# **The box's three accounts are laid where absent, once per box**, each a
# system account with no login shell, no home and its own group, then judged
# as a standing one is. None is laid per agent. **They are laid first**, so an
# account that cannot be laid or judged stops the run before any account of
# the agent's stands.
for box_account in "$GATECON_USER" "$ADMINCON_USER" "$ADMIN_USER"; do
  line=$(account_line "$box_account") || exit 1
  if [ -z "$line" ]; then
    root useradd --system --shell /usr/sbin/nologin --no-create-home --user-group "$box_account"
    printf '   laid %s, the box'"'"'s account\n' "$box_account"
  fi
  judge_box_account "$box_account"
done
# **The agent gets a home and the member does not.** The agent's tools run
# somewhere, and the retirement of 2026-09-11 found one of three agents with
# a home and the others without, which is the drift a script ends. The member
# runs nothing and owns one room of the operator's tree instead. **The home
# stands in the agent's folder** (#578), which is made first, root's, since
# useradd makes the home and not its parent. A five-digit mode, so no setgid
# bit of the base's survives.
laying "the folder $AGENT_FOLDER"
root install -d -o root -g root -m 00755 "$AGENT_FOLDER"
laid
laying "the account $AGENT_USER with its home $AGENT_HOME"
root useradd --system --shell /usr/sbin/nologin --create-home --home-dir "$AGENT_HOME" --user-group "$AGENT_USER"
laid
# **The home's project must be free on the drive** (#585, the Planner's ruling
# of 2026-11-16). The project is the agent's uid, which stands only once its
# account does, so this is judged here, before any other account of the
# agent's is made. A project the drive already carries with any usage or any
# limit is another's, or a limit an earlier run for this uid left, and the
# run refuses naming it rather than share it. repquota's CSV fields are fixed:
# the project, two statuses, the block counts used, soft and hard, a grace,
# the file counts used, soft and hard, and a grace. `-v` keeps a project that
# carries a limit and no usage, and `-n` names each project `#<id>`.
# project_free PROJECT ACCOUNT MOUNT WHAT: refuses where MOUNT carries
# PROJECT, ACCOUNT's uid, with any usage or any limit, so WHAT cannot take it.
project_free() {
  local report line who b_used b_soft b_hard f_used f_soft f_hard count
  report=$(root repquota -P -n -v -O csv "$3") \
    || die "the project quotas on $3 cannot be read (repquota), so whether project $1 is free is unknown"
  while IFS= read -r line; do
    IFS=, read -r who _ _ b_used b_soft b_hard _ f_used f_soft f_hard _ <<< "$line"
    [ "$who" = "#$1" ] || continue
    for count in "$b_used" "$b_soft" "$b_hard" "$f_used" "$f_soft" "$f_hard"; do
      [ "$count" = 0 ] \
        || die "project $1, $2's uid, is already in use on $3 (repquota: $line), so $4 cannot take it. deploy/HowToDeployANewAgent.md section 7 says when that project's limit is this script's to remove"
    done
  done <<< "$report"
}
if [ -n "${HOME_QUOTA+given}" ]; then
  HOME_PROJECT=$(id -u "$AGENT_USER")
  [[ "$HOME_PROJECT" =~ ^[1-9][0-9]*$ ]] || die "$AGENT_USER carries no uid a project can take: '$HOME_PROJECT'"
  project_free "$HOME_PROJECT" "$AGENT_USER" "$QUOTA_MOUNT" "the home"
fi
laying "the account $MEMBER_USER"
root useradd --system --shell /usr/sbin/nologin --no-create-home --user-group "$MEMBER_USER"
laid
# **shell-con's account is laid as the member's is, with --shell-con**: a system
# account with no login shell, no home and a group of its own, joining
# nothing, so its uid and gid are its own (weaver-admin-Spec section 9, which
# admin's load judges).
if [ "$SHELL_CON" -eq 1 ]; then
  laying "the account $SHELL_CON_USER"
  root useradd --system --shell /usr/sbin/nologin --no-create-home --user-group "$SHELL_CON_USER"
  laid
else
  printf "   no shell-con account or store: made without --shell-con, so a declaration that elects run_python or write_file refuses at load\n"
fi
laying "the group $ACCESS_GROUP"
root groupadd --system "$ACCESS_GROUP"
laid
laying "the group $GATE_GROUP"
root groupadd --system "$GATE_GROUP"
laid
GATECON_LINE=$(account_line "$GATECON_USER") || exit 1
[ -n "$GATECON_LINE" ] || die "$GATECON_USER does not stand after it was laid"
GATECON_UID=$(uid_in "$GATECON_LINE") || exit 1
[ "$GATECON_UID" -ne 0 ] || die "$GATECON_USER carries uid 0, and no access rule names root"
ADMIN_LINE=$(account_line "$ADMIN_USER") || exit 1
[ -n "$ADMIN_LINE" ] || die "$ADMIN_USER does not stand after it was laid"
ADMIN_UID=$(uid_in "$ADMIN_LINE") || exit 1
# **The gate-con account joins the gate group**, which the gate's door admits
# by (weaver-gate-Spec section 3, weaver-admin-Spec section 6), and never the
# agent's own group, so it reaches neither the agent's home nor its runtime
# directory. **The weaver-admin account joins the state group for passage and
# the access group for reading**, never the agent's own group: the worker's
# record reaches it on the service's intake, not through a group. **The admin-con
# account joins nothing** (weaver-admin-operator-contract section 8).
root usermod -aG "$GATE_GROUP" "$GATECON_USER"
root usermod -aG "$STATE_GROUP,$ACCESS_GROUP" "$ADMIN_USER"
# **The member holds its own group alone** (the operator's ruling of
# 2026-10-08 on #1): the territory is 0710 under that group, so the member
# passes to its own room by it, and the access group, which reads admin.log,
# worker.log, the declaration, the draft and the published save points, is
# not the member's.
# **The operator reads without sudo through its groups**: the declaration,
# the draft, the logs and the save points by the access group, past the
# territory, which the state group passes. The state
# group buys the operator passage of the territory and nothing more, the
# state room being the member's alone. The operator does not join the agent's
# own group: it does not dial the gate (weaver-gate-world-contract section 1).
# Root reads everything already, so root joins no group (#576).
[ "$ROOT_OPERATOR" -eq 1 ] || root usermod -aG "$STATE_GROUP,$ACCESS_GROUP" "$OPERATOR"
root chmod 2750 "$AGENT_HOME"
# **The home is capped before anything of the agent's runs** (#585). First the
# mark: the agent's folder, root's, takes the project without the inherit
# flag, so decommission.sh can tell a cap this script set from a stranger's
# project of the same number, and the agent, owning nothing of the folder,
# cannot change it. A folder made in a base that carries the inherit flag
# takes the flag too, and `chattr -p` leaves it, so the territory and the
# state room made in the folder below would join the home's project and count
# against its cap (CodeRabbit on #582): the flag is cleared first, in a call
# of its own. Then the project on the home and on everything useradd laid in
# it, and the inherit flag on its directories alone: **ext4 refuses the flag
# on any other file** (EOPNOTSUPP, #600), and useradd copies the skeleton's
# regular files in. The walk follows no link and hands chattr regular files
# and directories alone, which are all chattr sets anything on, and nothing
# of the agent's has run in the home yet. Then the project's block and inode
# limits on the drive.
if [ -n "${HOME_QUOTA+given}" ]; then
  laying "project $HOME_PROJECT on $AGENT_FOLDER"
  root chattr -P "$AGENT_FOLDER" \
    || die "the project inherit flag on $AGENT_FOLDER could not be cleared (chattr)"
  root chattr -p "$HOME_PROJECT" "$AGENT_FOLDER" \
    || die "$AGENT_FOLDER could not take project $HOME_PROJECT as the cap's mark (chattr)"
  laid
  root find -P "$AGENT_HOME" \( -type d -o -type f \) -exec chattr -p "$HOME_PROJECT" {} + \
    || die "$AGENT_HOME and what useradd laid in it could not take project $HOME_PROJECT (chattr)"
  root find -P "$AGENT_HOME" -type d -exec chattr +P {} + \
    || die "the directories of $AGENT_HOME could not take the project inherit flag (chattr)"
  laying "project $HOME_PROJECT's limits on $QUOTA_MOUNT"
  root setquota -P "$HOME_PROJECT" 0 "$HOME_QUOTA_KIB" 0 "$HOME_QUOTA_INODES" "$QUOTA_MOUNT" \
    || die "project $HOME_PROJECT's limits could not be set on $QUOTA_MOUNT (setquota)"
  laid
  printf '   %s capped at %s and %s files: project %s on %s\n' "$AGENT_HOME" "$HOME_QUOTA" "$HOME_QUOTA_INODES" "$HOME_PROJECT" "$QUOTA_MOUNT"
fi
printf '   %s uid %s, %s uid %s, %s uid %s, %s uid %s\n' \
  "$AGENT_USER" "$(id -u "$AGENT_USER")" "$MEMBER_USER" "$(id -u "$MEMBER_USER")" \
  "$GATECON_USER" "$GATECON_UID" "$ADMIN_USER" "$ADMIN_UID"
[ "$SHELL_CON" -eq 0 ] || printf '   %s uid %s\n' "$SHELL_CON_USER" "$(id -u "$SHELL_CON_USER")"
# **The declaration is rendered again with the uid the gate-con account
# holds**, and parse-checked again, before it is written.
DECLARATION_TEXT=$(render_declaration)
printf '%s\n' "$DECLARATION_TEXT" | python3 -c 'import sys, tomllib; tomllib.loads(sys.stdin.read())' 2>/dev/null \
  || die "the declaration rendered with $GATECON_USER's uid does not parse as TOML"
# **The rule written names the gate-con account's uid and nothing else**: the
# plan renders a placeholder, 65534, where the account is absent, so the
# rendered rule is asserted to be exactly `allowed-uids = [<its uid>]` here and
# again at the write, and refused otherwise.
rule_names_gatecon() {
  local rules
  [[ "$GATECON_UID" =~ ^[0-9]+$ ]] && [ "$GATECON_UID" -gt 0 ] && [ "$GATECON_UID" -ne 65534 ] \
    || die "$GATECON_USER's uid '$GATECON_UID' is not a uid an access rule may name"
  rules=$(grep -E '^allowed-uids' <<<"$DECLARATION_TEXT" || true)
  [ "$rules" = "allowed-uids = [$GATECON_UID]" ] \
    || die "the declaration's access rule reads '$rules', not allowed-uids = [$GATECON_UID] ($GATECON_USER alone), so it is not written"
}
rule_names_gatecon

say "territory"
# **The whole agent lives here, and the group passes and never writes** (the
# operator's ruling of 2026-10-07 on #1, refining 2026-10-02's #28 and #56).
# The territory is root's, grouped to the state group, 0710 and not setgid
# (the operator's ruling of 2026-10-08 on #1): the state group passes to what
# stands in it by name and lists nothing. The member holds that group as its
# primary group, and the operator and the weaver-admin account join it for
# passage. The
# agent's own uid holds it not, so it cannot pass the territory, which is the
# denial admin's load asks of it. Nothing written here takes the territory's
# group. Admin makes the member's room at `<territory>/state`, and the
# protection beneath sits on each file's own mode. The agent's uid, in no
# group of either, cannot enter. The state room is the member's own. The published save points go in
# `save-points/`, root:$ACCESS_GROUP 0750, where admin writes each copy 0640
# to the group and the manifest root 0644, so the group reads a save point and
# rewrites none.
# Five-digit modes, so no setgid bit survives however the base stands (#99
# area 2 review, K4): GNU install keeps one under a four-digit mode.
laying "the territory $HOME_DIR"
root install -d -o root -g "$STATE_GROUP" -m 00710 "$HOME_DIR"
laid
root install -d -o "$MEMBER_USER" -g "$MEMBER_USER" -m 0700 "$STATE_DIR"
root install -d -o root -g "$ACCESS_GROUP" -m 00750 "$SAVE_POINTS"
# **shell-con's store: shell-con's, 0700, empty** (weaver-admin-Spec section
# 9): shell-con makes its two folders in it, and admin refuses a store that
# holds anything else.
if [ "$SHELL_CON" -eq 1 ]; then
  laying "shell-con's store $SHELL_CON_STORE"
  root install -d -o "$SHELL_CON_USER" -g "$SHELL_CON_USER" -m 0700 "$SHELL_CON_STORE"
  laid
  printf '   %s laid, %s 0700\n' "$SHELL_CON_STORE" "$SHELL_CON_USER"
fi


say "declaration"
# **Written as root into root's directory**, root:$ACCESS_GROUP 0640 each:
# the declaration the operator edits from here with `sudoedit`, and the
# prompt draft, read through the access group. Neither is read
# by a uid outside the access group, and admin refuses a declaration grouped
# or moded otherwise (weaver-admin-Spec section 9). Nothing lands in the operator's
# home. The territory was refused above where it stood, so neither file is
# written over.
rule_names_gatecon
printf '%s\n' "$DECLARATION_TEXT" | root tee "$DECLARATION" >/dev/null
printf '%s' "$PROMPT_TEXT" | root tee "$PROMPT" >/dev/null
root chown root:"$ACCESS_GROUP" "$DECLARATION" "$PROMPT"
root chmod 0640 "$DECLARATION" "$PROMPT"
printf '   %s and %s written, root:%s 0640\n' "$DECLARATION" "$PROMPT" "$ACCESS_GROUP"

say "agent root, staged"
# **Root-owned and not group- or world-writable, or admin refuses it**, so it
# is made by root at 0755 with its files 0644. Every key the stack record
# holds is copied as written. `spu-binary` is this agent's `--spu` where given,
# and `territory` and `operator` are the agent's own.
laying "the staged agent root $STAGE"
root install -d -o root -g root -m 0755 "$STAGE"
laid
for key in $REQUIRED_KEYS $OPTIONAL_KEYS; do
  [ -e "$STACK/$key" ] || continue
  if [ "$key" = spu-binary ] && [ -n "$SPU_OVERRIDE" ]; then
    printf '%s\n' "$SPU_OVERRIDE" | root tee "$STAGE/$key" >/dev/null
  else
    root cp -- "$STACK/$key" "$STAGE/$key"
  fi
done
printf '%s\n' "$HOME_DIR" | root tee "$STAGE/territory" >/dev/null
printf '%s\n' "$OPERATOR_UID" | root tee "$STAGE/operator" >/dev/null
printf '%s\n' "$MODELS_ROOT" | root tee "$STAGE/models-root" >/dev/null
for required in ${REQUIRED_AT_LOAD[@]+"${REQUIRED_AT_LOAD[@]}"}; do printf '%s\n' "$required"; done \
  | root tee "$STAGE/required-at-load" >/dev/null
# **Gate-con's three keys, all or none** (weaver-admin-Spec section 9): the
# binary copied above with the stack's keys, and the config's and the key's
# paths in the part.
if [ -n "$GATE_CON_BINARY" ]; then
  printf '%s\n' "$GATE_CONFIG" | root tee "$STAGE/gate-con-config" >/dev/null
  printf '%s\n' "$GATE_KEY" | root tee "$STAGE/gate-con-key" >/dev/null
fi
root chmod 0644 "$STAGE"/*
printf '   staged at %s\n' "$STAGE"

say "the wall, verified rather than assumed"
# A refusal here leaves the root staged and not admitted.
# **The store's gate is the room itself**: the member writes its save points
# into the state territory, so the member must be able to write there and the
# agent's own uid must not be able to enter it.
if allows "$MEMBER_USER" -w "$STATE_DIR" && allows "$MEMBER_USER" -x "$STATE_DIR"; then
  printf '   %s can write its state room %s\n' "$MEMBER_USER" "$STATE_DIR"
else
  die "the member cannot write its state room $STATE_DIR: its passage or ownership is wrong"
fi
if allows "$AGENT_USER" -x "$STATE_DIR"; then
  die "THE AGENT'S UID CAN ENTER THE STATE ROOM $STATE_DIR: the wall is open"
else
  printf "   the agent's own uid cannot enter the state room, which is the wall the charter asks for\n"
fi

# **The member reads none of the access group's files**: it passes the
# territory by its own group and holds not the access group.
if allows "$MEMBER_USER" -r "$DECLARATION"; then
  die "THE MEMBER $MEMBER_USER CAN READ THE DECLARATION $DECLARATION: it holds the access group, or the file's mode is open"
fi
# **The agent's own uid cannot pass the territory** (the #94 survey's S1):
# admin's load refuses a territory the agent's uid can traverse, so one it
# could pass would refuse every load.
if allows "$AGENT_USER" -x "$HOME_DIR"; then
  die "THE AGENT'S UID CAN PASS THE TERRITORY $HOME_DIR: its group or mode is open, and admin would refuse every load"
else
  printf "   the agent's own uid cannot pass the territory, which is the denial admin checks\n"
fi
# **shell-con's uid cannot pass the territory either** (weaver-gate-shell-con-
# contract section 6): it holds no group of the agent's, so it reaches its
# store only as admin's start step hands it the store's descriptor, and no
# request reaches the state room's door, the declaration or the logs by path.
if [ "$SHELL_CON" -eq 0 ]; then
  :
elif allows "$SHELL_CON_USER" -x "$HOME_DIR"; then
  die "SHELL-CON'S UID CAN PASS THE TERRITORY $HOME_DIR: $SHELL_CON_USER holds a group of the territory's, or its mode is open"
else
  printf "   shell-con's uid cannot pass the territory: it reaches its store by the start step's descriptor alone\n"
fi

# **The access group reads and never writes** (the operator's ruling of
# 2026-10-07 on #1): the weaver-admin account, which holds it, reads the
# declaration and cannot rewrite it, the draft or the save points directory,
# since an account that could rewrite the declaration would choose what admin
# loads.
allows "$ADMIN_USER" -r "$DECLARATION" \
  || die "the weaver-admin account $ADMIN_USER cannot read the declaration $DECLARATION through $STATE_GROUP and $ACCESS_GROUP: the territory's or the file's group or mode is wrong"
for f in "$DECLARATION" "$PROMPT" "$SAVE_POINTS"; do
  if allows "$ADMIN_USER" -w "$f"; then
    die "THE ACCESS GROUP CAN WRITE $f: the weaver-admin account could rewrite what admin loads"
  fi
done
printf '   %s reads the declaration and writes nothing of the territory\n' "$ADMIN_USER"

# **The three box accounts hold exactly their groups of this agent**: the
# weaver-admin account the state group for passage and the access group for
# reading, never the agent's own group; the gate-con account the gate group, for the
# gate's door; the admin-con account none. **No box account holds a group
# outside what it may hold**, of this agent, of any other or outside the
# weaver- namespace (weaver-admin-Spec section 2), by the same allow-list as
# the judge above.
admin_groups=" $(id -Gn "$ADMIN_USER") "
[[ "$admin_groups" == *" $ACCESS_GROUP "* ]] || die "the weaver-admin account $ADMIN_USER does not hold $ACCESS_GROUP, so it cannot read the agent's log or its declaration"
[[ "$admin_groups" == *" $STATE_GROUP "* ]] || die "the weaver-admin account $ADMIN_USER does not hold $STATE_GROUP, so it cannot pass the territory"
gatecon_groups=" $(id -Gn "$GATECON_USER") "
[[ "$gatecon_groups" == *" $GATE_GROUP "* ]] || die "the gate-con account $GATECON_USER does not hold $GATE_GROUP, so the gate's door would turn it away"
admincon_groups=" $(id -Gn "$ADMINCON_USER") "
for box_account in "$GATECON_USER" "$ADMINCON_USER" "$ADMIN_USER"; do
  crossed=$(door_crossings "$box_account") || exit 1
  [ -z "$crossed" ] || die "the account $box_account holds $crossed, outside what the box's account may hold (weaver-admin-Spec section 2)"
done
printf '   %s holds%s, %s holds%s, %s holds%s\n' \
  "$ADMIN_USER" "${admin_groups% }" "$GATECON_USER" "${gatecon_groups% }" "$ADMINCON_USER" "${admincon_groups% }"

say "sudo rule"
# **Rendered and checked before anything was made (above), and staged and
# checked by visudo again here, then installed root 0440.** Each grant is one
# fixed command line with its arguments, so sudo matches it exactly and the
# weaver-admin account can pass none of its own.
laying "the sudo rule $SUDO_RULE, or its stage ${SUDO_RULE%/*}/.weaver-$NAME.*"
rule_stage=$(stage_rule) || exit 1
root mv -T -- "$rule_stage" "$SUDO_RULE"
laid "the sudo rule $SUDO_RULE"
printf '   %s installed: %s\n' "$SUDO_RULE" "$VERBS"
sudo -n -l -U "$ADMIN_USER" | sed -n '/may run the following/,$p' | sed 's/^/   /'

say "admission"
# **Moving the root into place is the admission**: before it every admin verb
# answers no_such_agent for this name, and after it the agent is admitted.
# From the admission on, a stop before the last step leaves no schema laid,
# and its note and refusals say so (the exit trap reads it only once admitted).
if [ "$NO_SCHEMA" -eq 0 ]; then
  SCHEMA_PENDING=1
  SCHEMA_RECOVERY=". No schema is laid yet, since the lay is this run's last step: then lay $SCHEMA_FILE with the lay-schema verb as root (deploy/HowToDeployANewAgent.md section 4)"
fi
laying "the agent root $AGENT_ROOT, admitted from its stage"
ADMITTING=1
root mv -T -- "$STAGE" "$AGENT_ROOT"
ADMITTED=1 LAYING=''
for i in "${!STANDING[@]}"; do
  [ "${STANDING[$i]}" != "the staged agent root $STAGE" ] || STANDING[i]="the agent root $AGENT_ROOT, admitted"
done
LAYING=''
printf '   %s admitted at %s\n' "$NAME" "$AGENT_ROOT"
# **The agent's own folder** (weaver-admin-Spec section 4), laid once the
# agent is admitted, so a run refused before the admission leaves none. A
# five-digit mode, so no setgid bit of /etc/weaver's survives.
laying "the folder $ETC_FOLDER"
root install -d -o root -g root -m 00755 "$ETC_FOLDER"
laid
printf '   %s laid, root:root 0755\n' "$ETC_FOLDER"
if [ -n "$GATE_CON_BINARY" ]; then
  laying "gate-con's part $GATE_PART"
  root install -d -o root -g "$GATECON_USER" -m 00750 "$GATE_PART"
  root "$SETFACL" -m "u:$ADMIN_USER:r-x" -- "$GATE_PART" \
    || die "weaver-admin's access entry could not be laid on $GATE_PART"
  laid
  printf '   %s laid, root:%s 0750, %s'"'"'s one r-x entry\n' "$GATE_PART" "$GATECON_USER" "$ADMIN_USER"
fi
say "made"
# **The group add applies to a login taken after it.** `usermod -aG` changes
# the account and not a process already running (#673, measured on the W4a
# run of 2026-09-25): a gate-con already running under the gate-con account
# cannot reach this agent's socket, nor a weaver-admin-service this agent's
# log, until it starts again, and an operator's shell takes its
# groups at a new login.
printf '   %s joined %s, and %s joined %s and %s: a gate-con or weaver-admin-service already running\n' "$GATECON_USER" "$GATE_GROUP" "$ADMIN_USER" "$STATE_GROUP" "$ACCESS_GROUP"
printf '   under either account takes the groups only when it starts again\n'
if [ "$ROOT_OPERATOR" -eq 0 ]; then
  printf '   %s joined groups %s and %s: a session that predates this run needs a new\n' "$OPERATOR" "$STATE_GROUP" "$ACCESS_GROUP"
  printf '   login before the groups apply (`newgrp` selects one group in one shell)\n'
fi
if [ "$ROOT_OPERATOR" -eq 1 ]; then
  printf '   the declaration %s is root'"'"'s: edit it with sudoedit, which keeps its owner, group and\n' "$DECLARATION"
  printf '   mode, since admin refuses any other\n'
else
  printf '   the declaration %s is root'"'"'s: edit it with sudoedit, and read it, the draft, the logs and\n' "$DECLARATION"
  printf '   the save points under %s through %s\n' "$HOME_DIR" "$ACCESS_GROUP"
fi
# **probe_connector VERB: the weaver-admin account reaches a line through its
# rule**, as the stand-in for weaver-admin-service: the operator's sudo (root's
# runuser in root mode) becomes the account, and that user runs `sudo -n`,
# which only the rule can satisfy. It succeeds only on the answer a new agent
# owes the verb, and prints what came back either way (Codex on #79). **A new
# agent holds no loop** (the operator's ruling of 2026-12-08), so the
# operator role's `validate` owes `config_invalid` naming `loop`: the loop's
# judgment runs last in admin's inventory (weaver-admin-Spec section 4), so
# that answer says every judgment before it passed. The observer role holds
# no `validate`, and its `read-loop` owes `no_loop`, the agent's folder judged
# and no loop found. **`read-loop` reads the loop's name on standard input**
# (weaver-admin-Spec section 4, several loops, by name), so the probe hands
# every verb `{"name":"default"}` through the drop's `--stdin`, which
# `validate` never reads; the drop's input is /dev/null otherwise.
probe_connector() {
  local said answer
  said=$(as_account --stdin <(printf '%s\n' '{"name":"default"}') "$ADMIN_USER" sudo -n "$ADMIN_BINARY" "$1" "$NAME" 2>&1) || true
  answer=$(printf '%s\n' "$said" | tail -n 1)
  printf '%s' "$answer"
  python3 -c '
import json, sys
try:
    d = json.loads(sys.argv[2])
except ValueError:
    sys.exit(1)
owed = {"validate": {"kind": "config_invalid", "field": "loop"}, "read-loop": {"kind": "no_loop"}}[sys.argv[1]]
sys.exit(0 if d == owed else 1)
' "$1" "$answer"
}
if [ "$ADMIN_BASE" = /etc/weaver/admin ]; then
  check_verb=read-loop
  [ "$CONNECTOR_ROLE" = operator ] && check_verb=validate
  if answer=$(probe_connector "$check_verb"); then
    printf '   %s ran %s through its rule: %s\n' "$ADMIN_USER" "$check_verb" "$answer"
  else
    die "$NAME is admitted, but the weaver-admin account $ADMIN_USER could not run $check_verb through $SUDO_RULE to the answer a new agent with no loop owes: $answer. Another sudo policy may override the rule. Listing what it grants the account is in deploy/HowToDeployANewAgent.md section 5."
  fi
fi
# **The agent's folder gets its labels** (deploy/selinux.sh): a folder made in
# another takes its label, and the home, state's room and the logs have their
# own. The folder it stands in may be a new disk's top, with no label yet, so
# that one is labelled too, alone, since other agents' folders lie in it.
# Before the service restarts, so nothing of the agent runs yet.
if ! label_selinux --top "$AGENT_DIR" "$AGENT_FOLDER"; then
  trap - EXIT
  die "$NAME stands made, but its folder could not be labelled for SELinux (said above), which blocks nothing today. Put the cause right, then run as root restorecon $AGENT_DIR and restorecon -R $AGENT_FOLDER. The weaver-admin service is not restarted, so it holds none of $NAME's groups: once every agent under $ADMIN_BASE is unloaded, run as root systemctl restart weaver-admin.socket weaver-admin.service$SCHEMA_RECOVERY"
fi
# **The weaver-admin service's units start once the accounts they name stand,
# and a service already running is restarted** (deploy/admin-service.sh). The
# stack laid and enabled them, and starts them itself only where both accounts
# stood, which they do from the first agent. The weaver-admin account has just
# joined this agent's groups, and a process's groups are fixed at its start, so
# a service started before this run reads none of this agent's log until it
# restarts, and **a restart ends every run that stands** (loaded_agents,
# deploy/admin-service.sh), so --apply refuses while any agent under the
# base is loaded, before anything is made. Under KillMode=process the restart
# signals no root program the service started (the operator contract section
# 8.4), so those processes are left; a run still ends when its intake ends with
# the service. A start already standing changes nothing. After the settle both units must read active, and systemd must
# have restarted the service no time in it (deploy/admin-service.sh).
# A refused step or a unit not active stops the run with a refusal that says
# the agent stands made: the agent is whole and needs no take-down, so the
# exit trap's note is not printed.
# **Only for the base the service serves**: it reads /etc/weaver/admin alone,
# so an agent made under another base is none of its, and the service the box
# runs for its other agents is not restarted for it.
if [ "$ADMIN_BASE" != "$ADMIN_SERVED_BASE" ]; then
  printf '   the weaver-admin service serves %s alone, so it is not restarted for an agent under %s\n' "$ADMIN_SERVED_BASE" "$ADMIN_BASE"
elif service_step_applies; then
  # Where the gate-con step follows, a refusal here stops the run before it,
  # so its recovery names the agent's path unit too.
  GATE_PATH_RECOVERY=""
  ! gate_path_step_applies || GATE_PATH_RECOVERY=", then systemctl enable --now $GATE_PATH_UNIT"
  UNLOADED_FIRST="once every agent under $ADMIN_BASE is unloaded (a restart ends every run that stands, and each one's show must answer unloaded),"
  # **Asked again just before the restart** (CodeRabbit on #844): a load that
  # began while this run made the agent would be ended by the restart, so
  # every agent the first check asked is asked again here, **with the
  # connectors' rules held out from before the ask until the service has
  # settled** (#860, hold_rules above). A run that stands leaves the
  # agent made and the service unrestarted, with the restart to run by hand.
  if ! hold_rules "${others-} $NAME"; then
    rules_back
    trap - EXIT
    die "$NAME stands made, but a connector's sudo rule could not be held out, so the weaver-admin service is not restarted and holds none of $NAME's groups: $UNLOADED_FIRST run as root systemctl enable weaver-admin.socket weaver-admin.service and systemctl restart weaver-admin.socket weaver-admin.service$GATE_PATH_RECOVERY$SCHEMA_RECOVERY"
  fi
  standing=$(ADMIN_PROGRAM=$ADMIN_BINARY; loaded_agents "${others-}")
  if [ -n "$standing" ]; then
    rules_back
    trap - EXIT
    die "$NAME stands made, but the weaver-admin service's restart, which ends every loaded run, is not run, since $standing, not unloaded. The service holds none of $NAME's groups until it restarts: $UNLOADED_FIRST run as root systemctl enable weaver-admin.socket weaver-admin.service and systemctl restart weaver-admin.socket weaver-admin.service$GATE_PATH_RECOVERY$SCHEMA_RECOVERY"
  fi
  if ! { root systemctl enable weaver-admin.socket weaver-admin.service && root systemctl try-restart weaver-admin.service \
    && root systemctl start weaver-admin.socket weaver-admin.service; }; then
    rules_back
    trap - EXIT
    die "$NAME stands made, but systemctl refused to enable, restart or start the weaver-admin service. Read why with journalctl -u weaver-admin.service, then run as root systemctl enable weaver-admin.socket weaver-admin.service and, $UNLOADED_FIRST systemctl restart weaver-admin.socket weaver-admin.service$GATE_PATH_RECOVERY$SCHEMA_RECOVERY"
  fi
  if ! admin_settled weaver-admin.socket weaver-admin.service; then
    rules_back
    trap - EXIT
    die "$NAME stands made, but the weaver-admin service is not active, or systemd restarted it in the settle, named above. Read why with journalctl -u weaver-admin.service, and once it is put right, $UNLOADED_FIRST run as root systemctl restart weaver-admin.socket weaver-admin.service$GATE_PATH_RECOVERY$SCHEMA_RECOVERY"
  fi
  rules_back
  printf '   enabled and started weaver-admin.socket and weaver-admin.service, whose accounts stand, the service restarted where it ran so it holds the groups of %s, both active after %s seconds and the service restarted by systemd no time\n' "$NAME" "$ADMIN_SETTLE"
fi
# **The agent's gate-con instance waits for its config** (the brief's
# decision 2): enabled and started where the unit's template stands, the
# `.path` unit alone, so nothing runs until gate-adopt lays the config. A
# refusal stops the run saying the agent stands made, as the service's does.
if gate_path_step_applies; then
  if ! root systemctl enable --now "$GATE_PATH_UNIT"; then
    trap - EXIT
    die "$NAME stands made, but systemctl refused to enable $GATE_PATH_UNIT. Read why with systemctl status $GATE_PATH_UNIT, then run as root systemctl enable --now $GATE_PATH_UNIT$SCHEMA_RECOVERY"
  fi
  printf '   enabled and started %s, which waits for %s\n' "$GATE_PATH_UNIT" "$GATE_CONFIG"
elif [ -n "$GATE_CON_BINARY" ]; then
  printf '   %s is not enabled: systemd lists no %s, does not manage this box, or this is not the base the service serves\n' "$GATE_PATH_UNIT" "$GATE_PATH_TEMPLATE"
fi
# **The schema, laid through admin** (weaver-admin-Spec section 4, the
# schema, laid): the file's bytes, read again here and framed with the digest
# judged at the plan, go to `weaver-admin lay-schema` as root on standard
# input, so admin writes the file and the key. Bytes changed since the plan
# refuse `digest` at admin. **It is the run's last step**, after the
# connector's probe, the weaver-admin service and gate-con's path unit, so a
# refused lay finds the agent whole and stops the run saying it stands made
# with no schema, as the service's refusals do. A refusal of a step before it
# stops the run before the lay, and says no schema is laid (SCHEMA_RECOVERY,
# and the exit trap's NO SCHEMA line). Under --no-schema nothing is laid and
# admin is not asked.
if [ "$NO_SCHEMA" -eq 0 ]; then
  say "schema"
  laying "the schema laid through lay-schema"
  # **Another admin verb in flight is waited out** (the planning seat's note of
  # 2026-12-12): the weaver-admin service stands before the lay, so a Weaver Web
  # verb may hold the agent's invocation lock when it lands. The lay is asked
  # again at most 3 times, 2 seconds apart, then refuses naming the verb in
  # flight. A lay that answers laid with the frame's sha256, again included,
  # is laid.
  SCHEMA_TRIES=0
  while :; do
    SCHEMA_TRIES=$((SCHEMA_TRIES + 1))
    SCHEMA_ANSWER=$(python3 -I -c '
import json, sys
body = open(sys.argv[1], "rb").read()
head = {"length": int(sys.argv[2]), "sha256": sys.argv[3], "form": "schema",
        "version": int(sys.argv[4]), "origin": sys.argv[5]}
sys.stdout.buffer.write((json.dumps(head, separators=(",", ":")) + "\n").encode() + body)
    ' "$SCHEMA_FILE" "$SCHEMA_BYTES" "$SCHEMA_SHA256" "$SCHEMA_VERSION" "$SCHEMA_ORIGIN" \
      | root env WEAVER_ADMIN_CONFIG="$ADMIN_BASE" "$ADMIN_BINARY" lay-schema "$NAME" 2>&1 | tail -n 1) || true
    SCHEMA_KIND=$(python3 -I -c '
import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    d = None
print(d.get("kind", "") if isinstance(d, dict) else "")
    ' "$SCHEMA_ANSWER")
    [ "$SCHEMA_KIND" = invocation_in_flight ] && [ "$SCHEMA_TRIES" -le 3 ] || break
    sleep 2
  done
  [ "$SCHEMA_KIND" != invocation_in_flight ] \
    || { trap - EXIT; die "$NAME is admitted and stands made, but another weaver-admin verb held it (invocation_in_flight) through $SCHEMA_TRIES lay-schema asks 2 seconds apart, so $SCHEMA_FILE is not laid. Lay it with the lay-schema verb as root once that verb has answered (deploy/HowToDeployANewAgent.md section 4)"; }
  python3 -I -c '
import json, sys
try:
    d = json.loads(sys.argv[1])
except ValueError:
    sys.exit(1)
sys.exit(0 if d.get("kind") == "schema_laid" and d.get("sha256") == sys.argv[2] else 1)
  ' "$SCHEMA_ANSWER" "$SCHEMA_SHA256" \
    || { trap - EXIT; die "$NAME is admitted and stands made, but lay-schema did not lay $SCHEMA_FILE: ${SCHEMA_ANSWER:-no answer}. Lay a schema with the lay-schema verb as root (deploy/HowToDeployANewAgent.md section 4)"; }
  laid
  SCHEMA_PENDING=0
  printf '   schema laid: %s, version %s, origin %s\n' "$SCHEMA_SHA256" "$SCHEMA_VERSION" "$SCHEMA_ORIGIN"
fi
printf '   no loop is installed: build the first one in Weaver Web, which lays it through the\n'
printf '   install-loop verb of %q for %s; a serving load refuses the agent until then,\n' "$ADMIN_BINARY" "$NAME"
printf '   then, once a loop is laid, validate it with the validate verb of that binary as root,\n'
[ "${#TOOL_SET[@]}" -eq 0 ] \
  || printf '   put the tool_text of its answer in the draft, since the prompt alone tells the model its tools,\n'
printf '   install its prompt while it is unloaded, from the draft %s, with the install-state verb of\n' "$PROMPT"
printf '   that binary as root, which needs no loop; the gate refuses every system line (deploy/HowToDeployANewAgent.md section 4),\n'
printf '   then prove its load with deploy/verify-load.sh as root (deploy/HowToDeployANewAgent.md section 4),\n'
printf '   then send a turn as %s (deploy/HowToDeployANewAgent.md section 4), whose gate admits it alone\n' "$GATECON_USER"
