#!/usr/bin/env bash
# page-names.sh WEAVERWEB: every name of Weaver Web's Workbench that the walk prints stands
# in that checkout's Workbench, as a page's own text. 0 where all stand, 1 where one does
# not, each named, and 2 where it could not look. WEAVERWEB is a checkout of WeaverWeb at
# the commit whose release the machine meets. Run it before an image is made: no test of
# this repository reads another's checkout, so nothing else compares the two.
set -uo pipefail
[ $# = 1 ] || { echo "usage: page-names.sh WEAVERWEB" >&2; exit 2; }
WALK=$(dirname -- "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")")/walk/weaver-setup
shown=("$1"/src/surfaces/templates/workbench*.html)
named=$1/src/surfaces/setup/workbench.rs
# A file that cannot be read is no answer: a name in it would count as missing.
for f in "${shown[@]}" "$named"; do
    [ -f "$f" ] && [ -r "$f" ] || { echo "no Workbench to read at $f" >&2; exit 2; }
done
# The names are the lines of the walk's one list that hold a plain text. PAGE_AGENT is the
# older Pair page's, which the Workbench does not name.
mapfile -t names < <(grep -E '^PAGE_[A-Z]+="[^$]*"$' "$WALK" | grep -v '^PAGE_AGENT=')
[ "${#names[@]}" -gt 0 ] || { echo "no names in $WALK" >&2; exit 2; }
rc=0
for line in "${names[@]}"; do
    name=${line#*=\"} name=${name%\"}
    # In a template the name begins an element's text, and in the source it is a whole word.
    if grep -qF -e ">$name<" -e ">$name " "${shown[@]}" || grep -qF -- "\"$name\"" "$named"; then echo "ok       $name"
    else echo "missing  $name (${line%%=*})"; rc=1; fi
done
exit $rc
