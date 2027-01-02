#!/bin/bash
# short-transcripts.sh FOLDER: the walk's refusals and stops in FOLDER, as one short text
# on standard output. Each transcript but clean-pass.txt gives one line, `== <name>
# <sha256>`, and under it the lines that the clean pass does not hold, in their order. The
# digest is the whole transcript's, so a letter changed in a line that the clean pass
# holds too, or two lines that changed places, still show.
#
# deploy/appliance/transcripts/refusals.txt is this text. To write it again:
#   bash tests/test-walk.sh FOLDER (an empty one); cp FOLDER/clean-pass.txt transcripts/
#   bash tests/short-transcripts.sh FOLDER >transcripts/refusals.txt
set -euo pipefail
export LC_ALL=C
D=${1:?name the folder of the transcripts}
[ -f "$D/clean-pass.txt" ] || { echo "no clean-pass.txt in $D" >&2; exit 2; }
for f in "$D"/*.txt; do
    n=${f##*/}; [ "$n" != clean-pass.txt ] || continue
    sum=$(sha256sum <"$f"); printf '== %s %s\n' "$n" "${sum%% *}"
    grep -vxF -f "$D/clean-pass.txt" -- "$f" || [ $? = 1 ]
done
