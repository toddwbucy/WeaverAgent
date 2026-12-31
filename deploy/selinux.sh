# shellcheck shell=bash
# **The agent's SELinux module** (weaver-admin-Spec section 12), one definition
# for every script that builds, loads, labels or removes it. Sourced, never
# run. Its source is deploy/selinux/: the rules, the labels and an empty
# interface file.
#
# - Built with the stack's binaries, on the machine that builds them, from
#   Fedora's macros: the packages selinux-policy-devel, m4 and make. It is
#   carried as selinux/weaver.pp of a carry set, and the machine that runs the
#   agent needs none of the three.
# - Loaded once the stack stands, and every folder of ours that stands is
#   labelled after it, since a file placed by a move or a copy keeps the label
#   it had.
# - Root loads its own copy, made in a folder of root's and compared with what
#   was built or carried, so no caller hands root a file that another account
#   writes.
# - Where SELinux is off nothing is loaded and nothing labelled, and the plan
#   says so. Where it is on and a tool is missing, an install refuses before
#   it changes anything.
# - Every domain is permissive: it records and blocks nothing.
#
# A script reaches root through admin_root (deploy/admin-service.sh), which is
# sourced before this file. load_selinux_module makes its copy beneath the
# script's PREFIX.
#
#   WEAVER_SELINUX_DEVEL  /usr/share/selinux/devel  the macros' folder, build only

SELINUX_MODULE=weaver
SELINUX_FILES="weaver.te weaver.fc weaver.if"
SELINUX_DEVEL=${WEAVER_SELINUX_DEVEL:-/usr/share/selinux/devel}
# The folders and files the module labels (deploy/selinux/weaver.fc), each as
# restorecon takes it. SelinuxModuleTests holds the two lists equal, but for
# /opt/weaver/lib, which Fedora's own policy labels: a library placed from a
# temporary folder keeps that folder's label until it is put right.
SELINUX_PATHS="/opt/weaver/bin /opt/weaver/lib /opt/weaver-web/bin /etc/weaver /var/lib/weaver-agent /mnt/weaver/state /srv/weaver-state /run/weaver.run /run/weaver-admin.sock /mnt/weaver/models /srv/weaver-models"

SELINUX_FS=/sys/fs/selinux
# The digest of the module this run built. Unset where it was carried, whose
# file root has checked against the set's manifest.
SELINUX_BUILT_SHA256=""

# **selinux_on**: SELinux is on here, read from the kernel's own files where
# the program that says it is missing.
selinux_on() {
  if command -v selinuxenabled >/dev/null; then selinuxenabled; else [ -e "$SELINUX_FS/enforce" ]; fi
}

# **selinux_tools_refusal**: why this machine, SELinux on, can load no module
# or label nothing. Nothing where it can, or where SELinux is off.
selinux_tools_refusal() {
  selinux_on || return 0
  { command -v semodule >/dev/null && command -v restorecon >/dev/null; } \
    || printf "SELinux is on here, and semodule or restorecon is not on PATH, so the agent's module could not be loaded or its folders labelled: install Fedora's policycoreutils"
}

# **selinux_loads**: SELinux is on here and its module tools stand.
selinux_loads() {
  selinux_on && [ -z "$(selinux_tools_refusal)" ]
}

# **selinux_build_refusal**: why the module cannot be built here, or nothing.
selinux_build_refusal() {
  local tool
  if [ ! -f "$SELINUX_DEVEL/Makefile" ]; then
    printf "no SELinux macros at %s: install Fedora's selinux-policy-devel, or name their folder in WEAVER_SELINUX_DEVEL" "$SELINUX_DEVEL"
    return 0
  fi
  for tool in make m4 checkmodule semodule_package; do
    command -v "$tool" >/dev/null || { printf 'no %s on PATH, which the SELinux module is built with' "$tool"; return 0; }
  done
}

# **build_selinux_module SOURCE OUT**: OUT/weaver.pp from SOURCE's three files,
# built in a folder made beside it, so nothing is written into SOURCE. The
# macros' makefile names its own place and reads this machine's policy name,
# so both are given.
build_selinux_module() {
  local work f rc=0
  work=$(mktemp -d "$2/.selinux-XXXXXX") || return 1
  for f in $SELINUX_FILES; do cp -- "$1/$f" "$work/$f" || rc=1; done
  [ "$rc" -ne 0 ] || make -C "$work" -f "$SELINUX_DEVEL/Makefile" \
    SHAREDIR="$(dirname -- "$SELINUX_DEVEL")" NAME=targeted "$SELINUX_MODULE.pp" >&2 || rc=1
  [ "$rc" -ne 0 ] || install -m 0644 -- "$work/$SELINUX_MODULE.pp" "$2/$SELINUX_MODULE.pp" || rc=1
  [ "$rc" -ne 0 ] || SELINUX_BUILT_SHA256=$(sha256sum < "$work/$SELINUX_MODULE.pp" | cut -d' ' -f1) || rc=1
  rm -rf -- "$work"
  return "$rc"
}

# **selinux_plan**: what this machine will do, in one line.
selinux_plan() {
  local refusal
  refusal=$(selinux_tools_refusal)
  if [ -n "$refusal" ]; then
    printf '%s' "$refusal"
  elif selinux_on; then
    printf 'load the SELinux module %s, whose domains record and block nothing, and label what stands of %s' "$SELINUX_MODULE" "$SELINUX_PATHS"
  else
    printf 'SELinux is off here: no module is loaded and nothing is labelled'
  fi
}

# **label_selinux [--top] [PATH...]**: each PATH that stands, and all beneath it, gets
# the label the loaded policy gives it. Every folder of ours without a PATH.
# After `--top` the first PATH is labelled alone, without what lies beneath it: a
# disk made new has no label, and what is made in its top folder takes that one's.
label_selinux() {
  local p refusal deep=-R
  selinux_on || return 0
  refusal=$(selinux_tools_refusal)
  [ -z "$refusal" ] || { printf '%s\n' "$refusal" >&2; return 1; }
  # shellcheck disable=SC2086
  [ $# -gt 0 ] || set -- $SELINUX_PATHS
  [ "${1:-}" != --top ] || { deep=""; shift; }
  for p; do
    # shellcheck disable=SC2086
    if admin_root test -e "$p"; then admin_root restorecon $deep -- "$p" || return 1; fi
    deep=-R
  done
}

# **selinux_standing_policy**: this machine's policy, as its package states
# itself, or `unknown`.
selinux_standing_policy() {
  local v
  v=$(rpm -q --qf '%{VERSION}-%{RELEASE}\n' selinux-policy 2>/dev/null) || v=unknown
  printf '%s\n' "$v"
}

# **root_module_copy FILE FOLDER**: FOLDER/weaver.pp, root's own copy of FILE,
# with the digest of what this run built, or else FILE's own.
root_module_copy() {
  local want got
  want=${SELINUX_BUILT_SHA256:-$(admin_root sha256sum -- "$1" | cut -d' ' -f1)} || return 1
  admin_root install -m 0600 -T -- "$1" "$2/$SELINUX_MODULE.pp" || return 1
  got=$(admin_root sha256sum -- "$2/$SELINUX_MODULE.pp" | cut -d' ' -f1) || return 1
  [ -n "$want" ] && [ "$got" = "$want" ] || {
    printf 'the SELinux module %s is not the one that was built: its sha256 is %s and not %s. Nothing of it is loaded.\n' "$1" "$got" "$want" >&2
    return 1
  }
}

# **load_selinux_module FILE BUILT_WITH**: root loads its own copy of FILE, over
# any earlier module of its name, and every folder of ours is labelled. A module may ask for
# something this machine's policy lacks and then does not load, so the refusal
# names both versions: BUILT_WITH is the install tuple's `selinux-policy`.
load_selinux_module() {
  local refusal copy rc=0
  selinux_on || return 0
  refusal=$(selinux_tools_refusal)
  [ -z "$refusal" ] || { printf '%s\n' "$refusal" >&2; return 1; }
  copy=$(admin_root mktemp -d "$PREFIX/.selinux-XXXXXX") || return 1
  if root_module_copy "$1" "$copy"; then
    admin_root semodule -i "$copy/$SELINUX_MODULE.pp" || rc=2
  else
    rc=1
  fi
  admin_root rm -rf -- "$copy" || true
  [ "$rc" -ne 1 ] || return 1
  [ "$rc" -eq 0 ] || {
    printf 'the SELinux module %s does not load on this machine. It is built for the policy %s, and this machine runs the policy %s. semodule says above what it lacks.\n' \
      "$SELINUX_MODULE" "${2:-unknown}" "$(selinux_standing_policy)" >&2
    return 1
  }
  label_selinux || {
    printf 'a folder of ours could not be labelled for SELinux. restorecon says above which.\n' >&2
    return 1
  }
}

# **selinux_module_stands**: 0 where the module is loaded here.
selinux_module_stands() {
  local listed
  selinux_loads || return 1
  listed=$(admin_root semodule -l) || return 1
  grep -qx -- "$SELINUX_MODULE" <<<"$listed"
}
