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
# - Where SELinux is off, or this machine has no semodule, nothing is loaded
#   and nothing labelled, and the plan says so.
# - Every domain is permissive: it records and blocks nothing.
#
# A script reaches root through admin_root (deploy/admin-service.sh), which is
# sourced before this file.
#
#   WEAVER_SELINUX_DEVEL  /usr/share/selinux/devel  the macros' folder, build only

SELINUX_MODULE=weaver
SELINUX_FILES="weaver.te weaver.fc weaver.if"
SELINUX_DEVEL=${WEAVER_SELINUX_DEVEL:-/usr/share/selinux/devel}
# The folders and files the module labels (deploy/selinux/weaver.fc), each as
# restorecon takes it. SelinuxModuleTests holds the two lists equal, but for
# /opt/weaver/lib, which Fedora's own policy labels: a library placed from a
# temporary folder keeps that folder's label until it is put right.
SELINUX_PATHS="/opt/weaver/bin /opt/weaver/lib /opt/weaver-web/bin /etc/weaver /var/lib/weaver-agent /srv/weaver-state /run/weaver.run /run/weaver-admin.sock /srv/weaver-models"

# **selinux_loads**: SELinux is on here and its module tools stand.
selinux_loads() {
  command -v selinuxenabled >/dev/null && command -v semodule >/dev/null && command -v restorecon >/dev/null \
    && selinuxenabled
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
  rm -rf -- "$work"
  return "$rc"
}

# **selinux_plan**: what this machine will do, in one line.
selinux_plan() {
  if selinux_loads; then
    printf 'load the SELinux module %s, whose domains record and block nothing, and label what stands of %s' "$SELINUX_MODULE" "$SELINUX_PATHS"
  else
    printf 'SELinux is off here, or semodule or restorecon is missing: no module is loaded and nothing is labelled'
  fi
}

# **label_selinux [PATH...]**: each PATH that stands, and all beneath it, gets
# the label the loaded policy gives it. Every folder of ours without a PATH.
label_selinux() {
  local p
  selinux_loads || return 0
  # shellcheck disable=SC2086
  [ $# -gt 0 ] || set -- $SELINUX_PATHS
  for p; do
    if admin_root test -e "$p"; then admin_root restorecon -R -- "$p" || return 1; fi
  done
}

# **selinux_standing_policy**: this machine's policy, as its package states
# itself, or `unknown`.
selinux_standing_policy() {
  local v
  v=$(rpm -q --qf '%{VERSION}-%{RELEASE}\n' selinux-policy 2>/dev/null) || v=unknown
  printf '%s\n' "$v"
}

# **load_selinux_module FILE BUILT_WITH**: root loads FILE, over any earlier
# one of its name, and every folder of ours is labelled. A module may ask for
# something this machine's policy lacks and then does not load, so the refusal
# names both versions: BUILT_WITH is the install tuple's `selinux-policy`.
load_selinux_module() {
  selinux_loads || return 0
  admin_root semodule -i "$1" || {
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
