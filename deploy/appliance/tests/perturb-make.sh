#!/usr/bin/env bash
# perturb-make.sh [NAME]: each property test-make.sh claims for make/check-parts
# and make/seal, removed in a scratch copy, must make test-make.sh fail on the check that
# names it. The repository itself is not touched, and each copy is removed after. NAME runs
# the row of that exact name alone, never every row whose name holds it.
#
# Every line of check-parts that reports a part gets one perturbation that drops what the
# part's check found and what it could not read. The rows below add one for each rule a
# check holds, and one for each of seal's refusals.
#
# JOBS=n, from 1 to 16, runs up to n rows at once, each in its own copy. The lines still
# come in the rows' order. A row the cap ends beside others runs once more, alone, after all
# the rest, and that run is its verdict. An interrupt or a termination ends every row that
# runs and removes its copy.
set -uo pipefail
ONLY=${1-}
# JOBS: how many rows run at once, 1 where it is not set. A row's suite runs a driver of its
# own in its last checks, which must take the default, so JOBS is not passed on.
JOBS=${JOBS-1}
if ! [[ $JOBS =~ ^([1-9]|1[0-6])$ ]]; then
    echo "REFUSED  JOBS is '$JOBS', and it takes a whole number from 1 to 16, so no row runs" >&2
    exit 2
fi
export -n JOBS
# The seconds one row's run of the suite may take.
CAP=900
# And beside other rows. There a row waits for the processor, and the cap is for one that hangs.
CAP_BESIDE=2700
ROOT=$(dirname -- "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")")
C_=make/check-parts S_=make/seal F_=make/finish FC_=make/finish-copy
# Fields: name @@ file @@ text to change @@ its replacement @@ the FAIL text that must appear.
# A row whose FAIL text is - plants nothing, its replacement being the text itself, and the
# suite must pass: a copy that fails by itself would make other rows read as caught.
P=(
 "nothing is planted@@$C_@@# Target: the WeaverTools appliance made from Fedora 45, and its making on our build VM,@@# Target: the WeaverTools appliance made from Fedora 45, and its making on our build VM,@@-"
 "A4's refusal reads as ok@@$C_@@    else line A4 missing \"the program check refuses@@    else line A4 ok \"the program check refuses@@check-parts A4:"
 "a check marked # runs when not root@@$C_@@    [ \"\$AS_ROOT\" = 1 ] && return 1@@    return 1@@check-parts, not as root: exit"
 "mokutil is not a part@@$C_@@    progs \$walk_progs mokutil realpath dirname@@    progs \$walk_progs realpath dirname@@mokutil, which the walk leaves to W3"
 "shell-con's library is no part@@$C_@@    || M+=(\"the 64-bit library \$lib,@@    || true || M+=(\"the 64-bit library \$lib,@@check-parts A5: no libgomp"
 "shell-con's library is taken by its name@@$C_@@    && [ \"\$(od -An -tx1 -N6 -- \"\$R\$real\" 2>/dev/null | tr -d ' \\n')\" = 7f454c460201 ] \\@@    && true \\@@check-parts A5: a 32-bit libgomp"
 "the version's grammar is not read@@$C_@@ || ! grep -qE '^appliance\\.version = [0-9]+\\.[0-9]+\$' -- \"\$st\"; then@@; then@@check-parts F3: a stamp whose version"
 "an account at uid 0 passes@@$C_@@    if ! { [ \"\$uid\" -gt 0 ] && [ \"\$uid\" -lt \"\$min\" ]; }; then@@    if ! { [ \"\$uid\" -lt \"\$min\" ]; }; then@@check-parts D2: the pair account with uid 0"
 "an account at UID_MIN passes@@$C_@@    if ! { [ \"\$uid\" -gt 0 ] && [ \"\$uid\" -lt \"\$min\" ]; }; then@@    if ! { [ \"\$uid\" -gt 0 ]; }; then@@check-parts D2 D5: the pair account at UID_MIN"
 "an account with a login shell passes@@$C_@@    [ \"\${shell##*/}\" = nologin ] || M+=@@    true || M+=@@check-parts D1: a connector account with a login shell"
 "an account in another group passes@@$C_@@    [ -z \"\$(gr_member_of \"\$a\")\" ] || M+=@@    true || M+=@@check-parts D1: a connector account in another group"
 "an account whose group has a member passes@@$C_@@    if [ \"\$g\" != \"\$a\" ] || [ -n \"\$(gr_by_gid \"\$gid\" 4)\" ]; then@@    if [ \"\$g\" != \"\$a\" ]; then@@check-parts D1: a connector account whose group has a member"
 "a folder's owner is not read@@$C_@@    if [ -z \"\$want\" ] || [ \"\$got_u\" != \"\$want\" ] || [ \"\$got_m\" != \"\$m\" ]; then@@    if [ -z \"\$want\" ] || [ \"\$got_m\" != \"\$m\" ]; then@@check-parts E: a pairing folder of the wrong owner"
 "a folder's mode is not read@@$C_@@    if [ -z \"\$want\" ] || [ \"\$got_u\" != \"\$want\" ] || [ \"\$got_m\" != \"\$m\" ]; then@@    if [ -z \"\$want\" ] || [ \"\$got_u\" != \"\$want\" ]; then@@check-parts E: a pairing folder of the wrong mode"
 "a folder on another filesystem passes@@$C_@@    [ \"\$(stat -c %d -- \"\$R\$p\" 2>/dev/null)\" = \"\$rdev\" ] || M+=@@    true || M+=@@check-parts E: a pairing folder on another filesystem"
 "a unit in any state passes I7@@$C_@@    case \$s in masked | masked-runtime | not-found | \"\") ;; *) M+=@@    case \$s in *) ;; x) M+=@@check-parts I7:"
 "sshd's throwaway key stays@@$C_@@        rm -f -- \"\$d/k\" \"\$d/k.pub\"; rm -rf@@        rm -rf@@check-parts, as root: the root changed, or the throwaway key stayed"
 "sshd reads the settings for no user@@$C_@@ -C user=root,host=localhost,addr=127.0.0.1 2>&1); kst=\$?;@@ 2>&1); kst=\$?;@@sshd was not asked as the list asks"
 "an empty wtmp passes@@$C_@@    absent /var/log/wtmp@@    :@@check-parts 2.13: wtmp standing"
 "seal runs without its three arguments@@$S_@@[ \"\$#\" = 3 ] || usage@@true || usage@@seal: no arguments"
 "seal takes any version@@$S_@@[[ \$VERSION =~ ^[0-9]+\\.[0-9]+\$ ]] || {@@true || {@@seal: version six"
 "seal takes any WeaverAgent commit@@$S_@@[[ \$WA =~ ^[0-9a-f]{40}\$ ]] || {@@true || {@@seal: short commit"
 "seal takes any WeaverWeb commit@@$S_@@[[ \$WW =~ ^[0-9a-f]{40}\$ ]] || {@@true || {@@seal: upper-case commit"
 "seal runs not as root@@$S_@@[ \"\$(id -u)\" = 0 ] || refuse@@true || refuse@@seal: not as root"
 "seal goes on with list 2 not done@@$S_@@if [ -n \"\$held\" ]; then@@if false; then@@seal: list 2 not done"
 "seal goes on with no line for list 2@@$S_@@if [ -z \"\$(awk '\$1 ~ /^2\\.[0-9]+\$/' <<<\"\$parts\")\" ]; then@@if false; then@@seal: no list 2 lines"
 "seal goes on with a digest it cannot read@@$S_@@body=\$(records) || refuse@@body=\$(records) || true@@seal: unreadable binary"
 "seal goes on when the stamp cannot be written@@$S_@@        || { rm -f -- \"\$st.part\"; refuse \"The stamp could not be written.\"@@        || { rm -f -- \"\$st.part\"; true \"The stamp could not be written.\"@@seal: stamp not writable"
 "the stamp stays when the MANIFEST cannot be written@@$S_@@    rm -f -- \"\$mf.part\"
    [ \"\$wrote_stamp\" = 0 ] || rm -f -- \"\$st\"
    refuse \"The MANIFEST could not be written whole@@    rm -f -- \"\$mf.part\"
    refuse \"The MANIFEST could not be written whole@@seal: MANIFEST not written"
 "seal takes no lock@@$S_@@flock -n 9 || refuse@@true || refuse@@seal: a second run during the first, at the stamp"
 "seal lets the lock go before the MANIFEST@@$S_@@mf=\$R\$REC/MANIFEST
@@mf=\$R\$REC/MANIFEST
flock -u 9
@@seal: a second run during the first, at the MANIFEST"
 "the stamp is written again on every run@@$S_@@if [ -f \"\$st\" ] && [ \"\$old_body\" = \"\$body\" ]@@if false && [ \"\$old_body\" = \"\$body\" ]@@seal: a second run"
 "the MANIFEST is written again on every run@@$S_@@if [ -f \"\$mf\" ] && cmp -s -- \"\$mf.part\" \"\$mf\"; then@@if false; then@@seal: a second run"
 "the MANIFEST lists itself@@$S_@@ -not -path \"\${REC#/}/MANIFEST\" -not@@ -not@@seal: the MANIFEST's form"
 "the MANIFEST lists grubenv@@$S_@@          -not -path boot/grub2/grubenv -print0@@          -print0@@seal: the MANIFEST's form"
 "the MANIFEST's paths are the scratch root's@@$S_@@ | sed 's|  |  /|' \\@@ | sed \"s|  |  \$ROOTED/|\" \\@@seal: the MANIFEST's form"
 "the MANIFEST leaves out the links@@$S_@@          && find \"\${starts[@]}\" -xdev -type l -printf '/%p\\0%l\\0' | links_format )@@          && true )@@seal: the MANIFEST's form"
 "check-parts never sees the running machine@@$C_@@[ \"\$(stat -c %d:%i -- \"\$ROOTED\" 2>/dev/null)\" = \"\$(stat -c %d:%i -- / 2>/dev/null)\" ] && RUNNING=1@@:@@check-parts last: exits"
 "the credential secret is not checked on the running machine@@$C_@@absent /var/lib/systemd/credential.secret
if [ \"\$RUNNING\" = 1 ]; then@@if [ \"\$RUNNING\" = 1 ]; then@@check-parts last: the credential secret"
 "2.13 is checked on the running machine@@$C_@@if [ \"\$RUNNING\" = 1 ]; then line 2.13 last@@if false; then line 2.13 last@@check-parts last: exits"
 "seal holds on a line that reads last@@$S_@@ && \$2 != \"ok\" && \$2 != \"last\" && @@ && \$2 != \"ok\" && @@seal: on the running machine"
 "finish takes an argument@@$F_@@[ \"\$#\" = 0 ] || {@@true || {@@finish: an argument is refused"
 "finish runs not as root@@$F_@@[ \"\$(id -u)\" = 0 ] || refuse@@true || refuse@@finish: not as root"
 "finish runs under another root@@$F_@@    || refuse \"Finish acts on the running machine@@    || true \"Finish acts on the running machine@@finish: under another root"
 "finish runs without the stamp@@$F_@@[ -f \"\$R/etc/weaver-appliance/stamp\" ] || refuse@@true || refuse@@finish: without the stamp"
 "finish runs without the MANIFEST@@$F_@@[ -f \"\$R/etc/weaver-appliance/MANIFEST\" ] || refuse@@true || refuse@@finish: without the MANIFEST"
 "finish runs with a part missing@@$F_@@if [ -n \"\$held\" ]; then@@if false; then@@finish: a part check-parts reads missing"
 "finish runs when check-parts did not finish@@$F_@@if [ \"\$rc\" != 0 ]; then
    l=\$(beside@@if false; then
    l=\$(beside@@finish: check-parts did not finish"
 "finish powers off with something standing@@$F_@@if [ \"\${#stands[@]}\" -gt 0 ]; then@@if false; then@@finish: a removal that did not take"
 "the random seed is not removed@@$F_@@rm -f -- \"\$R/var/lib/systemd/random-seed\"@@:@@finish: a sealed running machine"
 "the random seed's service is not stopped@@$F_@@out=\$(systemctl stop systemd-random-seed.service 2>&1); rc=\$?@@out=; rc=0@@finish: after the power-off"
 "the random seed is removed before its service stops@@$F_@@out=\$(systemctl stop systemd-random-seed.service 2>&1); rc=\$?
[ \"\$rc\" = 0 ] || refuse \"systemd-random-seed did not stop: \$(said \"\$out\" \"\$rc\")\" \"Stop it with systemctl stop systemd-random-seed.service, then run finish again.\"
rm -f -- \"\$R/var/lib/systemd/random-seed\"@@rm -f -- \"\$R/var/lib/systemd/random-seed\"
out=\$(systemctl stop systemd-random-seed.service 2>&1); rc=\$?
[ \"\$rc\" = 0 ] || refuse \"systemd-random-seed did not stop: \$(said \"\$out\" \"\$rc\")\" \"Stop it with systemctl stop systemd-random-seed.service, then run finish again.\"@@finish: a sealed running machine"
 "the temporary files are not removed@@$F_@@find \"\$R/tmp\" \"\$R/var/tmp\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + 2>/dev/null@@:@@finish: a sealed running machine"
 "the logs are not emptied@@$F_@@find \"\$R/var/log\" -xdev -type f -exec truncate -s 0 -- {} + 2>/dev/null@@:@@finish: a sealed running machine"
 "the journal's files stay@@$F_@@find \"\$R/var/log/journal\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + 2>/dev/null@@:@@finish: the journal or a rotated log stands"
 "the rotated logs stay@@$F_@@ \\( -name '*.gz' -o -name '*.[0-9]' -o -name '*.old' \\) -delete 2>/dev/null@@ -name nothing -delete 2>/dev/null@@finish: the journal or a rotated log stands"
 "journald keeps writing to /var@@$F_@@out=\$(journalctl --relinquish-var 2>&1); rc=\$?@@out=; rc=0@@finish: after the power-off"
 "auditd is not stopped@@$F_@@if ! out=\$(auditctl --signal stop 2>&1); then@@if ! out=\$(true); then@@finish: after the power-off"
 "finish goes on when auditd does not stop@@$F_@@    refuse \"auditctl did not stop auditd: \${l:-it said nothing}\"@@    true \"auditctl did not stop auditd: \${l:-it said nothing}\"@@finish: an auditd that does not stop refuses"
 "finish's audit refusal says no words@@$F_@@auditctl did not stop auditd: \${l:-it said nothing}@@auditctl did not stop auditd@@finish: an auditd that does not stop refuses"
 "fc's hosts read refusal says no words@@$FC_@@/etc/hosts could not be read: \$(said \"\$(cat -- \"\$R/etc/hosts\" 2>&1 >/dev/null)\" \"\$?\")\"@@/etc/hosts could not be read.\"@@finish-copy job: hosts-read refusing"
 "wtmp is emptied, not removed@@$F_@@rm -f -- \"\$R/var/log/wtmp\"@@:@@finish: a sealed running machine"
 "wheel is not read@@$C_@@        gr_member_of \"\$STARTING\" | grep -qx wheel || M+=@@        true || M+=@@check-parts H1: a starting account outside wheel"
 "the first password's expiry is not read@@$C_@@        [ \"\$sh_last\" = 0 ] || M+=@@        true || M+=@@check-parts H1: a first password not expired"
 "an empty first password passes@@$C_@@        case \$sh_pw in '' | '!'* | '*'*)@@        case \$sh_pw in '!'* | '*'*)@@check-parts H1: an empty first password"
 "root's lock is not read@@$C_@@        [ \"\${root_pw:0:1}\" = '!' ] || M+=@@        true || M+=@@check-parts H1: root's password not locked"
 "the home is not read@@$C_@@        { [ -d \"\$R\$home\" ] && [@@        { true || [@@check-parts H1: a starting account with no home"
 "the starting account's SSH password is not read@@$C_@@                grep -qixF -- \"passwordauthentication no\" <<<\"\$t\" || M+=(\"sshd reading passwordauthentication no for \$STARTING\")@@                true || M+=(\"sshd reading passwordauthentication no for \$STARTING\")@@check-parts H2: the starting account with a password login over SSH is missing"
 "the starting account counts as a preparing one@@$C_@@ && \$1 != s { print \$1 }'@@ { print \$1 }'@@check-parts, as root: exit"
 "the walk's network reader is not checked@@$C_@@for f in read-lines.py read-disks.py read-net.py settings; do@@for f in read-lines.py read-disks.py settings; do@@check-parts G1: the walk's network reader not installed"
 "the address lines script is not compared@@$C_@@if [ -f \"\$R\$d\" ] && ! cmp -s -- \"\$R\$d\" \"\$REPO/walk/address-issue\"; then@@if false; then@@check-parts I8: an address lines script that differs"
 "Fedora's built-in LLMNR value is not counted@@$C_@@llmnr=resolve
main=@@llmnr=no
main=@@check-parts I9: no LLMNR drop-in"
 "resolved's drop-ins are read in the wrong order@@$C_@@grep -E '\.conf\$'; done | LC_ALL=C sort -u)@@grep -E '\.conf\$'; done | LC_ALL=C sort -ru)@@check-parts I9: a later drop-in"
 "2.19 reads no header of cloud-init's@@$C_@@        M+=(\"/etc/hosts without cloud-init's header\")@@        :@@check-parts 2.19: cloud-init's header"
 "2.19 reads no name of another machine@@$C_@@    [ -z \"\$k\" ] || M+=(\"/etc/hosts naming@@    true || M+=(\"/etc/hosts naming@@check-parts 2.19: a line naming the build target"
 "2.19 reads a name inside a comment@@$C_@@        { sub(/#.*/, \"\"); for@@        { for@@check-parts 2.19: a comment's name was read"
 "2.20 reads no timer stamp@@$C_@@    [ -z \"\$k\" ] || M+=(\"no timer stamps@@    true || M+=(\"no timer stamps@@check-parts 2.20: a timer stamp"
 "2.20 reads no drift@@$C_@@    absent /var/lib/chrony/drift@@    :@@check-parts 2.20: chrony's drift"
 "2.21 reads cloud-init's connection too@@$C_@@ -maxdepth 1 ! -name '*cloud-init*')@@ -maxdepth 1)@@check-parts 2.6: cloud-init's NetworkManager connection"
 "the running machine's listener is not read@@$C_@@if [ \"\$RUNNING\" = 1 ] && ! lacking ss \"what listens on port 5355\"; then
    l=\$(ss@@if false; then
    l=\$(ss@@check-parts I9: ss on the running machine"
 "I8 reads no unit file@@$C_@@owned \"\$u\" root 644 file@@:@@check-parts I8: no unit for the address lines at boot"
 "I8 takes any unit file@@$C_@@if [ -f \"\$R\$u\" ] && ! cmp -s -- \"\$R\$u\"@@if false && ! cmp -s -- \"\$R\$u\"@@check-parts I8: a unit for the address lines that differs"
 "I8 takes a unit not enabled@@$C_@@[ \"\$s\" = enabled ] || M+=(\"weaver-address-issue@@true || M+=(\"weaver-address-issue@@check-parts I8: the address lines' unit not enabled"
 "fc takes four words@@$FC_@@[ \"\$#\" = 5 ] || usage@@true || usage@@finish-copy: four words are refused"
 "fc takes any verb@@$FC_@@case \$VERB in plan | start | job) ;; *) usage ;; esac@@case \$VERB in *) ;; esac@@finish-copy: a verb it does not know"
 "fc takes any account's name@@$FC_@@[[ \$ACCOUNT =~ ^[a-z_][a-z0-9_-]{0,31}\$ ]] || {@@true || {@@finish-copy: an account's name it cannot be"
 "fc takes any version@@$FC_@@[[ \$VERSION =~ ^[0-9]+\\.[0-9]+\$ ]] || {@@true || {@@finish-copy: a version that is not two numbers"
 "fc takes any WeaverAgent commit@@$FC_@@[[ \$WA =~ ^[0-9a-f]{40}\$ ]] || {@@true || {@@finish-copy: a short WeaverAgent commit"
 "fc takes any WeaverWeb commit@@$FC_@@[[ \$WW =~ ^[0-9a-f]{40}\$ ]] || {@@true || {@@finish-copy: an upper-case WeaverWeb commit"
 "fc runs not as root@@$FC_@@[ \"\$(id -u)\" = 0 ] || refuse@@true || refuse@@finish-copy: not as root"
 "fc runs under another root@@$FC_@@    || refuse \"finish-copy acts on the running copy@@    || true \"finish-copy acts on the running copy@@finish-copy: under another root"
 "fc takes an account that does not stand@@$FC_@@[ -n \"\$uid\" ] || refuse@@true || refuse@@finish-copy: an account that does not stand"
 "fc takes root@@$FC_@@ || [ \"\$uid\" = 0 ]; then refuse@@; then refuse@@finish-copy: root is not the preparing account"
 "fc takes the starting account@@$FC_@@if [ \"\$ACCOUNT\" = \"\$STARTING\" ] ||@@if false ||@@finish-copy: the starting account is not the preparing account"
 "fc takes a system account@@$FC_@@|| refuse \"\$ACCOUNT is a system account@@|| true \"\$ACCOUNT is a system account@@finish-copy: a system account"
 "fc takes another account beside@@$FC_@@[ -z \"\$others\" ] || refuse@@true || refuse@@finish-copy: a starting account that already stands"
 "fc goes on with a part it does not do@@$FC_@@if [ -n \"\$outside\" ]; then@@if false; then@@finish-copy: plan: a part missing that the job does not do"
 "fc refuses when the list differs@@$FC_@@outside=\$(awk -v keep=\" \$keep \" '\$2 == \"missing\" && index(keep, \" \" \$1 \" \") == 0 { print }' <<<\"\$parts\")@@outside=\$(awk -v keep=\" \$keep \" '(\$2 == \"missing\") != (index(keep, \" \" \$1 \" \") > 0) { print }' <<<\"\$parts\")@@finish-copy plan: a subset of the copy's parts"
 "fc goes on when check-parts did not finish@@$FC_@@{ [ \"\$rc\" = 0 ] || [ \"\$rc\" = 1 ]; } || refuse@@true || refuse@@finish-copy: check-parts did not finish"
 "fc goes on with no line for list 2@@$FC_@@[ -n \"\$(awk '\$1 ~ /^2\\.[0-9]+\$/' <<<\"\$parts\")\" ] || refuse@@true || refuse@@finish-copy: no list 2 lines"
 "fc start does not read the parts@@$FC_@@start)
    parts_read \"\$COPY_PARTS\"
@@start)
@@finish-copy: start: a part missing that the job does not do"
 "fc start copies no walk@@$FC_@@cp -p -- \"\$REPO\"/walk/* \"\$R\$RUN_DIR/walk/\"@@true@@finish-copy start: the copy in /run/weaver-finish"
 "fc start's folder is not 0700@@$FC_@@mkdir -m 0700 -- \"\$R\$RUN_DIR\"@@mkdir -- \"\$R\$RUN_DIR\"@@finish-copy start: the copy in /run/weaver-finish"
 "fc start goes on when systemd-run fails@@$FC_@@|| refuse \"systemd-run did not start the job@@|| true \"systemd-run did not start the job@@finish-copy start: systemd-run failing"
 "fc job reads no parts@@$FC_@@parts_read \"\$COPY_PARTS\"
# 1. The session.@@# 1. The session.@@finish-copy job: an act before plan's reading"
 "fc job writes nothing to the serial console@@$FC_@@if [ \"\$VERB\" = job ] && [ -w \"\$TTY\" ]; then printf@@if false; then printf@@finish-copy job: a whole copy"
 "fc job waits for no session@@$FC_@@while sessions; do@@while false; do@@finish-copy job: the order of its calls"
 "fc job waits for a session without bound@@$FC_@@|| refuse \"\$ACCOUNT still has a session@@|| true \"\$ACCOUNT still has a session@@finish-copy job: a session that stands past the bound"
 "fc job ends no user manager@@$FC_@@loginctl terminate-user \"\$ACCOUNT\" >/dev/null 2>&1@@:@@finish-copy job: the order of its calls"
 "fc job waits for no process@@$FC_@@while pgrep -u \"\$ACCOUNT_UID\" >/dev/null 2>&1; do@@while false; do@@finish-copy job: processes that stand past the bound"
 "fc job waits for a process without bound@@$FC_@@|| refuse \"Processes of@@|| true \"Processes of@@finish-copy job: processes that stand past the bound"
 "fc job leaves cloud-init's files@@$FC_@@rm -rf -- \"\$R/etc/cloud\" \"\$R/var/lib/cloud\"@@:@@finish-copy job: a whole copy"
 "fc job leaves the connection files@@$FC_@@find \"\$R/etc/NetworkManager/system-connections\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + 2>/dev/null@@:@@finish-copy job: a whole copy"
 "fc job leaves cloud-init's drop-in@@$FC_@@find \"\$R/etc/NetworkManager/conf.d\" -mindepth 1 -maxdepth 1 -name '*cloud-init*' -exec rm -rf -- {} + 2>/dev/null@@:@@finish-copy job: a whole copy"
 "fc job goes on when userdel fails@@$FC_@@        && refuse \"userdel did not take out \$ACCOUNT@@        && true \"userdel did not take out \$ACCOUNT@@finish-copy job: userdel failing"
 "fc job leaves the sudo rule@@$FC_@@find \"\$R/etc/sudoers.d\" -mindepth 1 -maxdepth 1 -exec rm -f -- {} + 2>/dev/null@@:@@finish-copy job: a whole copy"
 "fc job lays no rule for the starting account@@$FC_@@    && visudo -cf \"\$R\$SUDO_RULE.new\" && mv -f -- \"\$R\$SUDO_RULE.new\" \"\$R\$SUDO_RULE\"; } 2>&1) \\@@    && visudo -cf \"\$R\$SUDO_RULE.new\"; } 2>&1) \\@@finish-copy job: weaver's sudo rule"
 "fc job lays a rule visudo did not read in the cut@@$FC_@@    && visudo -cf \"\$R\$SUDO_RULE.new\" && mv -f@@    && mv -f@@finish-copy job: a rule refused in the cut"
 "fc job reads no rule before the cut@@$FC_@@out=\$(visudo -cf \"\$R\$RECORD/sudo-rule\" 2>&1) || refuse@@out=\$(true) || refuse@@finish-copy job: visudo refusing refuses before the cut"
 "fc job writes the staged rule over an earlier run's@@$FC_@@out=\$({ rm -f -- \"\$R\$RECORD/sudo-rule\" && printf@@out=\$({ printf@@finish-copy job: a second start after"
 "2.5 takes a rule of any text@@$C_@@        cmp -s -- \"\$R\$SUDO_RULE\"@@        true || cmp -s -- \"\$R\$SUDO_RULE\"@@check-parts 2.5: a rule that asks a password"
 "2.5 takes a rule visudo refuses@@$C_@@out=\$(visudo -cf \"\$R\$SUDO_RULE\" 2>&1) || M+=@@out=\$(true) || M+=@@check-parts 2.5: a rule visudo refuses"
 "2.5 needs no rule for the starting account@@$C_@@    owned \"\$SUDO_RULE\" root 440 file@@    :@@check-parts 2.5: no rule for the starting account"
 "2.5 takes an /etc/sudoers that does not read the folder@@$C_@@        || M+=(\"/etc/sudoers ending in the include@@        || true || M+=(\"/etc/sudoers ending in the include@@check-parts 2.5: an /etc/sudoers that does not read the folder"
 "2.5 reads a numeric user's rule as a comment@@$C_@@ && l !~ /^#[0-9]/ { next }@@ { next }@@check-parts 2.5: an /etc/sudoers with a numeric user's rule after the include"
 "fc job reads a numeric user's rule as a comment@@$FC_@@ && l !~ /^#[0-9]/ { next }@@ { next }@@finish-copy job: sudoers-uid refusing refuses before the cut"
 "fc job lays a rule sudo does not read@@$FC_@@    || refuse \"/etc/sudoers does not end@@    || true \"/etc/sudoers does not end@@finish-copy job: sudoers refusing refuses before the cut"
 "2.5 counts the starting account's rule as another@@$C_@@ -mindepth 1 -maxdepth 1 ! -path \"\$R\$SUDO_RULE\")@@ -mindepth 1 -maxdepth 1)@@check-parts, as root: exit"
 "fc job's starting account is in no wheel@@$FC_@@--groups wheel @@@@finish-copy job: a whole copy"
 "fc job sets no first password@@$FC_@@out=\$(printf '%s:%s\\n' \"\$STARTING\" \"\$STARTING\" | chpasswd 2>&1)@@out=\$(true)@@finish-copy job: a whole copy"
 "fc job expires no first password@@$FC_@@out=\$(chage --lastday 0 \"\$STARTING\" 2>&1)@@out=\$(true)@@finish-copy job: a whole copy"
 "fc job locks no root password@@$FC_@@out=\$(usermod --password '!' root 2>&1)@@out=\$(true)@@finish-copy job: a whole copy"
 "fc job goes on when useradd fails@@$FC_@@|| unmake_starting \"useradd did not make@@|| true \"useradd did not make@@finish-copy job: useradd refusing refuses before the cut"
 "fc job goes on when chpasswd fails@@$FC_@@|| refuse \"chpasswd did not@@|| true \"chpasswd did not@@finish-copy job: chpasswd refusing refuses before the cut"
 "fc job goes on when chage fails@@$FC_@@|| refuse \"chage did not@@|| true \"chage did not@@finish-copy job: chage refusing refuses before the cut"
 "fc job goes on when usermod fails@@$FC_@@|| refuse \"usermod did not@@|| true \"usermod did not@@finish-copy job: usermod refusing refuses before the cut"
 "fc job keeps the machine identity@@$FC_@@out=\$({ : >\"\$R/etc/machine-id\" && chmod 0444 -- \"\$R/etc/machine-id\"; } 2>&1) || refuse@@out=\$({ chmod 0444 -- \"\$R/etc/machine-id\"; } 2>&1) || refuse@@finish-copy job: the machine identity after the cut"
 "fc job keeps the credential secret@@$FC_@@rm -f -- \"\$R/var/lib/systemd/credential.secret\"
@@
@@finish-copy job: a whole copy"
 "fc job keeps the host keys@@$FC_@@rm -f -- \"\$R\"/etc/ssh/ssh_host_*@@:@@finish-copy job: a whole copy"
 "fc job stops no NetworkManager@@$FC_@@systemctl stop NetworkManager.service || refuse@@true || refuse@@finish-copy job: after the power-off"
 "fc job goes on when NetworkManager does not stop@@$FC_@@systemctl stop NetworkManager.service || refuse@@systemctl stop NetworkManager.service || true@@finish-copy job: nm-stop failing"
 "fc job stops no chronyd@@$FC_@@if systemctl --quiet is-active chronyd.service; then@@if false; then@@finish-copy job: after the power-off"
 "fc job goes on when chronyd does not stop@@$FC_@@systemctl stop chronyd.service || refuse@@systemctl stop chronyd.service || true@@finish-copy job: chronyd-stop failing"
 "fc job keeps NetworkManager's state@@$FC_@@find \"\$R/var/lib/NetworkManager\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + 2>/dev/null@@:@@finish-copy job: a whole copy"
 "fc job keeps the drift and the timer stamps@@$FC_@@rm -f -- \"\$R/var/lib/chrony/drift\" \"\$R\"/var/lib/systemd/timers/stamp-*@@:@@finish-copy job: a whole copy"
 "fc job keeps the keys@@$FC_@@find \"\$R\$d\" -xdev -name 'authorized_keys*' -exec rm -f -- {} + 2>/dev/null@@:@@finish-copy job: keys under /home and /var on their own filesystems"
 # The job's key scan under /home has no row: no key there reaches it. An entry in /home
 # that no account names refuses at every verb, and a named home loses its SSH folder and
 # everything beyond /etc/skel's copies at the cut, so dropping /home from KEY_ROOTS fails
 # no case that the other walls let pass. /home stays in KEY_ROOTS as a second wall.
 "fc job reads no key under /var@@$FC_@@KEY_ROOTS=\"/ /root /home /var\"@@KEY_ROOTS=\"/ /root /home\"@@finish-copy job: keys under /home and /var on their own filesystems"
 "2.4 reads / alone@@$C_@@for d in / /root /home /var; do found@@for d in / /root; do found@@check-parts 2.4: a key under /home on its own filesystem"
 "fc job keeps the histories@@$FC_@@find \"\$R\$d\" \\( -name '.*history' -o -name .lesshst -o -name .viminfo \\) -prune -exec rm -rf -- {} + 2>/dev/null@@:@@finish-copy job: a whole copy"
 "fc job keeps the histories under /home@@$FC_@@# Every shell history, at any depth, as 2.12 finds them.
for d in /root /home; do@@# Every shell history, at any depth, as 2.12 finds them.
for d in /root; do@@finish-copy job: a whole copy"
 "fc job empties no package cache@@$FC_@@bounded dnf clean all || refuse@@true || refuse@@finish-copy job: a whole copy"
 "fc job goes on when dnf fails@@$FC_@@|| refuse \"dnf did not@@|| true \"dnf did not@@finish-copy job: dnf refusing refuses before the cut"
 "fc job keeps lastlog2 and cloud-init's sshd drop-in@@$FC_@@rm -f -- \"\$R/var/lib/lastlog/lastlog2.db\" \"\$R/etc/ssh/sshd_config.d/50-cloud-init.conf\"@@:@@finish-copy job: a whole copy"
 "fc job writes no /etc/hosts@@$FC_@@    out=\$({ printf '%s\\n' \"\$kept\" >\"\$R/etc/hosts\"; } 2>&1) || refuse@@    out=\$(true) || refuse@@finish-copy job: a whole copy"
 "fc job keeps cloud-init's hosts header@@$FC_@@        /^# Your system has configured .manage_etc_hosts./ { cloud = 1 }
@@@@finish-copy job: a whole copy"
 "fc job keeps the template's blank lines@@$FC_@@        cloud && /^[[:space:]]*(#|\$)/ { next }@@        cloud && /^#/ { next }@@finish-copy job: the build target's /etc/hosts"
 "fc job keeps the build target's names@@$FC_@@for (i = 2; i <= k; i++) if (!(f[i] in known)) next; print@@print@@finish-copy job: a whole copy"
 "fc start runs while a job runs@@$FC_@@    inactive | failed) ;;@@    *) ;;@@finish-copy: start: a job that still runs"
 "fc takes the job's record with another uid@@$FC_@@[ \"\$(head -n 1 -- \"\$R\$RECORD/starting-account\" 2>/dev/null)\" = \"\$s_uid\" ]@@true@@finish-copy: a starting account the job's record names with another uid"
 "fc knows no starting account of its own@@$FC_@@        OURS=1 kept=\$STARTING@@        :@@finish-copy plan: the job's own starting account"
 "fc takes a group of the starting account's name@@$FC_@@        if awk -F: -v n=\"\$STARTING\" '\$1 == n { f = 1 } END { exit !f }' \"\$R/etc/group\" 2>/dev/null; then@@        if false; then@@finish-copy: a group named for the starting account"
 "fc takes a home of the starting account's name@@$FC_@@        if [ -e \"\$R/home/\$STARTING\" ] || [ -L \"\$R/home/\$STARTING\" ]; then@@        if false; then@@finish-copy: a home named for the starting account"
 "fc's parts hold no H3@@$FC_@@COPY_PARTS=\"F3 H1 H3 @@COPY_PARTS=\"F3 H1 @@finish-copy plan: H3: exit"
 "fc's parts hold no 2.22@@$FC_@@2.19 2.20 2.21 2.22 2.23 2.24 2.25\"@@2.19 2.20 2.21 2.23 2.24 2.25\"@@finish-copy plan: on a copy"
 "the cut's parts hold no 2.22@@$FC_@@2.8 2.20 2.21 2.22 2.23 2.24 2.25\"@@2.8 2.20 2.21 2.23 2.24 2.25\"@@finish-copy job: a whole copy"
 "fc job reads no parts before the cut@@$FC_@@parts_read \"\$CUT_PARTS\"
@@@@finish-copy job: reading refusing took the way in"
 "fc job marks the cut before userdel@@$FC_@@its sudo rule.\"
out=\$(userdel \"\$ACCOUNT\" 2>&1); ust=\$?@@its sudo rule.\"
CUT=1
out=\$(userdel \"\$ACCOUNT\" 2>&1); ust=\$?@@finish-copy job: userdel refusing took the way in"
 "fc job's refusal does not say the way in stands@@$FC_@@        if [ \"\$CUT\" = 0 ]; then@@        if false; then@@finish-copy job: session refusing took the way in"
 "fc job leaves the starting account its record failed@@$FC_@@    if awk -F: -v n=\"\$STARTING\" '\$1 == n { f = 1 } END { exit !f }' \"\$R/etc/passwd\"; then@@    if false; then@@finish-copy job: the record's refusal left weaver standing"
 "fc job makes its own starting account again@@$FC_@@if [ \"\$OURS\" = 1 ]; then
    say@@if false; then
    say@@finish-copy job: a second start after chpasswd"
 "fc job stops no timer@@$FC_@@systemctl stop '*.timer' || refuse@@true || refuse@@finish-copy job: after the power-off"
 "fc job goes on when the timers do not stop@@$FC_@@|| refuse \"The timers did not stop@@|| true \"The timers did not stop@@finish-copy job: timers refusing refuses before the cut"
 "fc job keeps the account files' backups@@$FC_@@for f in \$BACKUPS; do rm -f -- \"\$R\$f\"; done@@:@@finish-copy job: a whole copy"
 "fc job keeps its record@@$FC_@@rm -rf -- \"\$R\$RECORD\"
@@@@finish-copy job: a whole copy"
 "fc job goes on when seal fails@@$FC_@@[ \"\$rc\" = 0 ] || refuse \"seal did not@@true || refuse \"seal did not@@finish-copy job: seal refusing"
 "fc job goes on when finish fails@@$FC_@@[ \"\${PIPESTATUS[0]}\" = 0 ] || refuse@@true || refuse@@finish-copy job: finish refusing"
 "fc job leaves a half-made account after useradd@@$FC_@@    if awk -F: -v n=\"\$STARTING\" '\$1 == n { f = 1 } END { exit !f }' \"\$R/etc/passwd\"; then@@    if false; then@@finish-copy job: useradd failing partway left weaver standing"
 "fc job does not check the clean-up of the starting account@@$FC_@@            || refuse \"\$1\" \"\$STARTING stands half made@@            || true \"\$1\" \"\$STARTING stands half made@@finish-copy job: a failed clean-up's words"
 "fc job says nothing of the starting account's state@@$FC_@@refuse \"\$1\" \"\$STARTING does not stand. \$2\"@@refuse \"\$1\" \"\$2\"@@finish-copy job: useradd failing did not say weaver's state"
 "fc job refuses a userdel that wrote the account files@@$FC_@@    awk -F: -v n=\"\$ACCOUNT\" '\$1 == n { f = 1 } END { exit !f }' \"\$R/etc/passwd\" \\
        && refuse@@    true \\
        && refuse@@finish-copy job: userdel failing partway"
 "fc job runs userdel -r@@$FC_@@out=\$(userdel \"\$ACCOUNT\" 2>&1); ust=\$?@@out=\$(userdel -r \"\$ACCOUNT\" 2>&1); ust=\$?@@finish-copy job: the order of its calls"
 "fc job leaves the preparing account's home@@$FC_@@out=\$(rm -rf -- \"\$R\$HOME_OF\" 2>&1) || refuse@@out=\$(true) || refuse@@finish-copy job: userdel failing partway"
 "fc job leaves the preparing account's mail spool@@$FC_@@out=\$(rm -f -- \"\$R/var/spool/mail/\$ACCOUNT\" 2>&1) || refuse@@out=\$(true) || refuse@@finish-copy job: userdel failing partway"
 "fc job takes any home@@$FC_@@home_sound \"\$HOME_OF\" \\@@true \\@@finish-copy job: home refusing refuses before the cut"
 "fc job takes the connection files before the cut@@$FC_@@parts_read \"\$CUT_PARTS\"
@@find \"\$R/etc/NetworkManager/system-connections\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + 2>/dev/null
parts_read \"\$CUT_PARTS\"
@@finish-copy job: reading refusing took the way in"
 "the cut's parts hold no 2.21@@$FC_@@2.8 2.20 2.21 2.22 2.23 2.24 2.25\"@@2.8 2.20 2.22 2.23 2.24 2.25\"@@finish-copy job: a whole copy"
 "the cut's parts hold no 2.6@@$FC_@@2.5 2.6 2.8 2.20 2.21 2.22 2.23 2.24 2.25\"@@2.5 2.8 2.20 2.21 2.22 2.23 2.24 2.25\"@@finish-copy job: a whole copy"
 "fc job's refusal does not name the connection files@@$FC_@@, the host keys and the connection files stand as they stood.@@ and the host keys stand as they stood.@@finish-copy job: session refusing took the way in"
 "fc job bounds no wait@@$FC_@@out=\$(timeout --kill-after=10 \"\$BOUND\" \"\$@\" 2>&1); rc=\$?@@out=\$(\"\$@\" 2>&1); rc=\$?@@finish-copy job: the order of its calls"
 "fc job reads a timeout as a failure@@$FC_@@[ \"\$rc\" != 124 ] && [ \"\$rc\" != 137 ] || refuse \"\$* did not end@@true || refuse \"\$* did not end@@finish-copy job: dnf-hang refusing refuses before the cut"
 "fc job stops the timers unbounded@@$FC_@@bounded systemctl stop '*.timer'@@systemctl stop '*.timer'@@finish-copy job: timers-hang refusing refuses before the cut"
 "fc job stops NetworkManager unbounded@@$FC_@@bounded systemctl stop NetworkManager.service@@systemctl stop NetworkManager.service@@finish-copy job: nm-hang failing refuses"
 "I8 reads no tmpfiles line@@$C_@@owned \"\$t\" root 644 file@@:@@check-parts I8: no tmpfiles line for the address lines' folder"
 "I8 takes any tmpfiles line@@$C_@@if [ -f \"\$R\$t\" ] && ! cmp -s -- \"\$R\$t\"@@if false && ! cmp -s -- \"\$R\$t\"@@check-parts I8: a tmpfiles line that differs"
 "lacking finds every program@@$C_@@    command -v -- \"\$1\" >/dev/null 2>&1 && return 1
@@    return 1
@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "an unread line reads ok@@$C_@@    elif [ -n \"\$unread\" ]; then@@    elif false; then@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "a missing line hides what it could not read@@$C_@@\"\$joined\${unread:+, and not read: \$unread}\"@@\"\$joined\"@@check-parts A1: missing beside unread"
 "an unread reading exits 0@@$C_@@[ \"\$COUNT_UNREAD\" = 0 ] || exit 3@@true@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "the last line counts no unread@@$C_@@\$COUNT_NOTRUN not run, \$COUNT_UNREAD unread, @@\$COUNT_NOTRUN not run, @@a complete root's last line"
 "A1 reads cloud-init with no rpm@@$C_@@no_rpm \"cloud-init removed\" || @@@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "A5 reads the packages with no rpm@@$C_@@no_rpm \"the packages sudo and coreutils\" || @@@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "2.6 reads cloud-init with no rpm@@$C_@@no_rpm \"the package cloud-init\" || @@@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "2.7 reads a guest agent with no rpm@@$C_@@if ! no_rpm \"a guest agent's package\"; then@@if true; then@@check-parts A1 A5 2.6 2.7 2.25: with no rpm on the machine reading"
 "2.23 reads sshd's units with no systemctl@@$C_@@if ! lacking systemctl \"sshd.service and sshd.socket, off\"; then@@if true; then@@check-parts I1 I7 I8 I11 2.23: with no systemctl"
 "I1 reads NetworkManager with no systemctl@@$C_@@lacking systemctl \"NetworkManager.service, enabled\" || @@@@check-parts I1 I7 I8 I11 2.23: with no systemctl"
 "I7 reads the masks with no systemctl@@$C_@@lacking systemctl \"every unit masked\" ||
@@@@check-parts I1 I7 I8 I11 2.23: with no systemctl"
 "I8 reads its unit with no systemctl@@$C_@@if ! lacking systemctl \"weaver-address-issue.service, enabled\"; then@@if true; then@@check-parts I1 I7 I8 I11 2.23: with no systemctl"
 "F4 reads its unit with no systemctl@@$C_@@    lacking systemctl \"the unit \$u, enabled\" || [@@    [@@check-parts F4 I1 I7 I8 I11 2.23: with no systemctl"
 "I4 reads coredump with no systemd-analyze@@$C_@@if ! lacking systemd-analyze \"coredump's settings\"; then@@if true; then@@check-parts I4: with no systemd-analyze"
 "H2 runs with no sshd@@$C_@@    if lacking sshd \"sshd's settings\" || lacking@@    if lacking@@check-parts H2: with no sshd"
 "H2 runs with no ssh-keygen@@$C_@@ || lacking ssh-keygen \"sshd's settings, read with a throwaway key\"; then@@; then@@check-parts H2: with no ssh-keygen"
 "A4 runs with no python3@@$C_@@elif lacking python3 \"the stack's program check\"; then
    report A4
@@@@check-parts A4: with no python3"
 "I9 runs with no ss@@$C_@@if [ \"\$RUNNING\" = 1 ] && ! lacking ss \"what listens on port 5355\"; then@@if [ \"\$RUNNING\" = 1 ]; then@@check-parts I9: with no ss"
 "seal seals over an unread item@@$S_@@if [ -n \"\$unread\" ]; then
    echo \"Not sealed. check-parts could not read@@if false; then
    echo \"Not sealed. check-parts could not read@@seal: with no rpm"
 "seal calls an unread item not done@@$S_@@ && \$2 != \"unread\" { print }@@ { print }@@seal: with no rpm"
 "finish powers off over an unread part@@$F_@@if [ -n \"\$unread\" ] && [ -z \"\$held\" ]; then@@if false; then@@finish: with no rpm it refuses"
 "finish-copy plans over an unread part@@$FC_@@    if [ -n \"\$unread\" ]; then
        say \"Not finished. check-parts could not read@@    if false; then
        say \"Not finished. check-parts could not read@@finish-copy plan: with no rpm"
 "H2's copy keeps each Include pointing at the machine reading@@$C_@@args=\"\$args \\\"\$top\$p\\\"\"@@args=\"\$args \\\"\$p\\\"\"@@check-parts H2, on another root: the root's own drop-ins, nested include and link read"
 "H2's copy takes no nested include@@$C_@@q+=(\"\$((dep + 1)) \$dir/\${m##*/}\")@@[ \"\$dep\" = 0 ] && q+=(\"\$((dep + 1)) \$dir/\${m##*/}\")@@check-parts H2, on another root: the root's own drop-ins, nested include and link read"
 "H2's copy follows a link on the machine reading@@$C_@@        if [ -L \"\$R\$out/\$c\" ]; then
            n=\$((n + 1))@@        if false; then
            n=\$((n + 1))@@check-parts H2, on another root: the root's own drop-ins, nested include and link read"
 "H2's copy takes a relative Include from the machine reading@@$C_@@                    case \$a in /*) p=\$a ;; *) p=/etc/ssh/\$a ;; esac@@                    case \$a in /*) p=\$a ;; *) p=\$a ;; esac@@check-parts H2, on another root: a relative Include"
 "H2's copy has no depth bound@@$C_@@[ \"\$dep\" -le 16 ] || { M+=@@true || { M+=@@check-parts H2, on another root: includes deeper than sshd's 16"
 "H2's copy takes a file it cannot read@@$C_@@[ -f \"\$R\$real\" ] && [ -r \"\$R\$real\" ] \\
@@[ -f \"\$R\$real\" ] \\
@@check-parts H2, on another root: a settings file the root holds that cannot be read"
 "H2's copy is left in the scratch folder@@$C_@@rm -rf -- \"\$d/settings\"; @@@@check-parts H2, on another root: the root's own drop-ins, nested include and link read"
 "H2 copies the settings on the running machine too@@$C_@@        if [ \"\$RUNNING\" = 0 ]; then
            if sshd_tree@@        if true; then
            if sshd_tree@@check-parts H2, on the running machine"
 "H2 on another root reads the root's main file in place@@$C_@@if sshd_tree \"\$d/settings\"; then cfg=\$d/settings/etc/ssh/sshd_config; else cfg=; fi@@if sshd_tree \"\$d/settings\"; then :; else cfg=; fi@@check-parts H2, on another root: the root's own drop-ins, nested include and link read"
 "fc's job unit takes no context@@$FC_@@out=\$(systemd-run --unit=\"\$UNIT\" --collect --no-block \"\${UNIT_OPTS[@]}\" @@out=\$(systemd-run --unit=\"\$UNIT\" --collect --no-block @@finish-copy start: exit"
 "fc's reading takes no context@@$FC_@@--wait --pipe --quiet --collect \"\${UNIT_OPTS[@]}\" @@--wait --pipe --quiet --collect --expand-environment=no @@finish-copy plan: in a unit with the job's context"
 "fc plan reads outside a unit@@$FC_@@    if [ \"\$VERB\" = job ]; then
        MAKE_ROOT=@@    if true; then
        MAKE_ROOT=@@finish-copy plan: a refusal in the unit alone"
 "fc's reading is not waited for@@$FC_@@--unit=\"\$READ_UNIT\" --wait --pipe@@--unit=\"\$READ_UNIT\" --pipe@@finish-copy plan: in a unit with the job's context"
 "the units read $ and %@@$FC_@@UNIT_OPTS=(--expand-environment=no -p@@UNIT_OPTS=(-p@@finish-copy start: exit"
 "fc's reading carries no test settings@@$FC_@@ \${MAKE_SCRATCH+-E \"MAKE_SCRATCH=\$MAKE_SCRATCH\"}@@@@finish-copy start: the reading's unit"
 "fc's reading's refusal names no unit@@$FC_@@\$([ \"\$VERB\" = job ] || echo \", read in the unit \$READ_UNIT\")@@@@finish-copy: plan: a reading whose unit does not start"
 "check-parts says no words@@$C_@@    printf '%s' \"\${l:-it exited \$2 and said nothing}\"
}
# lacking@@    printf '%s' \"it exited \$2\"
}
# lacking@@check-parts H2, on another root: an ssh-keygen"
 "ssh-keygen's words are not kept@@$C_@@which ssh-keygen did not make: \$(said \"\$kg\" \"\$kst\")@@which ssh-keygen did not make@@check-parts H2, on another root: an ssh-keygen"
 "sshd's words are not kept@@$C_@@M+=(\"sshd -T, which did not run: \$(said \"\$t\" \"\$kst\")\")@@M+=(\"sshd -T, which did not run\")@@check-parts H2, on another root: an sshd -T that does not run is"
 "sshd's words for the starting account are not kept@@$C_@@which did not run: \$(said \"\$t\" \"\$?\")\")@@which did not run\")@@for the starting account"
 "sshd's status is not kept@@$C_@@M+=(\"sshd -T, which did not run: \$(said \"\$t\" \"\$kst\")\")@@M+=(\"sshd -T, which did not run: \$(said \"\$t\" 0)\")@@an sshd -T that fails with no words"
 "fc says no words@@$FC_@@    printf '%s' \"\${l:-it exited \$2 and said nothing}\"
}
# bounded@@    printf '%s' \"it exited \$2\"
}
# bounded@@finish-copy job: nm-stop failing refuses"
 "fc's timers refusal says no words@@$FC_@@again after the cut: \$(said \"\$out\" \"\$?\")\"@@again after the cut.\"@@finish-copy job: timers refusing"
 "fc's NetworkManager refusal says no words@@$FC_@@written again: \$(said \"\$out\" \"\$?\")\"
if@@written again.\"
if@@finish-copy job: nm-stop failing refuses"
 "fc's chronyd refusal says no words@@$FC_@@its drift would be written again: \$(said \"\$out\" \"\$?\")\"@@its drift would be written again.\"@@finish-copy job: chronyd-stop failing refuses"
 "fc's hosts refusal says no words@@$FC_@@\"/etc/hosts could not be written: \$(said \"\$out\" \"\$?\")\"@@\"/etc/hosts could not be written.\"@@finish-copy job: hosts refusing"
 "fc's record refusal says no words@@$FC_@@could not be written in \$RECORD: \$(said \"\$out\" \"\$?\")\"@@could not be written in \$RECORD.\"@@finish-copy job: record refusing"
 "fc's stopped check-parts says no words@@$FC_@@did not run to its end: \$(said \"\$(beside \"\$parts\")\" \"\$rc\")\"@@did not run to its end: \$(said \"\" \"\$rc\")\"@@finish-copy: check-parts did not finish"
 "fc's missing list 2 says no words@@$FC_@@. It said: \$(said \"\$parts\" \"\$rc\")\"@@.\"@@finish-copy: no list 2 lines"
 "finish's stopped check-parts says no words@@$F_@@did not run to its end: \${l:-it exited \$rc and said nothing}\"@@did not run to its end\"@@finish: check-parts did not finish"
 "an earlier making's first-login drop-in passes@@$C_@@    absent /etc/ssh/sshd_config.d/90-weaver-first-login.conf
@@@@check-parts H2: the first login's drop-in of earlier makings, standing, is missing"
 "the preset is not read@@$C_@@    [ \"\$v\" = disable ] || M+=(\"the preset disable \$u@@    true || M+=(\"the preset disable \$u@@check-parts H4: no preset of the appliance's, so Fedora's enables sshd at the first boot, is missing"
 "the presets are read last name first@@$C_@@grep -E '\\.preset\$'; done | LC_ALL=C sort -u)@@grep -E '\\.preset\$'; done | LC_ALL=C sort -ru)@@check-parts H4: a preset read before the appliance's that enables sshd is missing"
 "a preset in /etc hides none of its name@@$C_@@            break
        done
    done < <(for dd in \$PRESET_DIRS@@        done
    done < <(for dd in \$PRESET_DIRS@@check-parts H4: the appliance's preset hidden by an empty one of its name in /etc is missing"
 "a unit no preset names reads disabled@@$C_@@    echo enable
}@@    echo disable
}@@check-parts H4: with no preset at all, systemd enables every unit, and that is missing"
 "no-auto-default is not read@@$C_@@elif [ \"\$nad_v\" != '*' ]; then@@elif false; then@@check-parts I10: no drop-in for no-auto-default, so every wired card comes up by DHCP, is missing"
 "no-auto-default is read in any section@@$C_@@             m && /^[[:space:]]*no-auto-default@@             /^[[:space:]]*no-auto-default@@check-parts I10: the key under another section is missing"
 "a list changed by += or -= is read whole@@$C_@@if [[ \$nad =~ ^[[:space:]]*no-auto-default[[:space:]]*[-+]= ]]; then@@if false; then@@check-parts I10: a list changed by -= is missing"
 "/etc's drop-ins are read before the main file@@$C_@@    echo /etc/NetworkManager/NetworkManager.conf
    nm_dropins /etc/NetworkManager/conf.d
@@    nm_dropins /etc/NetworkManager/conf.d
    echo /etc/NetworkManager/NetworkManager.conf
@@check-parts I10: NetworkManager's order"
 "a drop-in in /etc hides none in /run@@$C_@@    nm_dropins /run/NetworkManager/conf.d /etc/NetworkManager/conf.d
@@    nm_dropins /run/NetworkManager/conf.d
@@check-parts I10: the appliance's drop-in hidden by an empty one of its name in /etc is missing"
 "the file NetworkManager writes is not read@@$C_@@    echo /var/lib/NetworkManager/NetworkManager-intern.conf)@@    true)@@check-parts I10 2.8: the file NetworkManager writes itself, read last, unsetting it is missing"
 "sshd enabled in the appliance passes@@$C_@@        case \$st in enabled | enabled-runtime | linked | linked-runtime | alias) M+=(\"\$u off, not \$st\") ;; esac@@        :@@check-parts 2.23: sshd.service enabled in the appliance is missing"
 "rpm runs on a root with no database@@$C_@@    [ ! -L \"\$R/var/lib/rpm\" ] && [ -f \"\$R/var/lib/rpm/rpmdb.sqlite\" ] && return 1
    U+=@@    return 1
    U+=@@check-parts: a root with no rpm database"
 "SSH stays on after the cut@@$FC_@@        bounded systemctl --root=\"\$ROOTED\" disable -- \"\$u\" || refuse \"\$u could not be disabled: \$(said \"\$out\" \"\$?\")\" ;;@@        : ;;@@finish-copy job: SSH off after the cut"
 "a disable that fails goes on@@$FC_@@|| refuse \"\$u could not be disabled: \$(said \"\$out\" \"\$?\")\" ;;@@|| true ;;@@finish-copy job: a disable that fails"
 "SSH is disabled with no bound@@$FC_@@        bounded systemctl --root=\"\$ROOTED\" disable -- \"\$u\"@@        systemctl --root=\"\$ROOTED\" disable -- \"\$u\"@@finish-copy job: SSH off after the cut"
 "a unit already off is disabled again@@$FC_@@    case \$st in
    enabled | enabled-runtime | linked | linked-runtime | alias)@@    case enabled in
    enabled | enabled-runtime | linked | linked-runtime | alias)@@finish-copy job: SSH off after the cut"
 "SSH goes off before the cut@@$FC_@@say \"The cut: from here no account can log in over SSH, and these lines are the record.\"@@systemctl --root=\"\$ROOTED\" disable -- sshd.service >/dev/null 2>&1; say \"The cut: from here no account can log in over SSH, and these lines are the record.\"@@finish-copy job: SSH off after the cut"
 "check-parts accepts an identity reading uninitialized@@$C_@@    M+=(\"the machine identity, an empty file, not uninitialized, which makes a first boot\")@@    :@@check-parts 2.1: a machine identity reading uninitialized, a first boot, is missing"
 "fc writes uninitialized as the identity@@$FC_@@out=\$({ : >\"\$R/etc/machine-id\" && chmod 0444@@out=\$({ printf 'uninitialized\\n' >\"\$R/etc/machine-id\" && chmod 0444@@finish-copy job: the machine identity after the cut"
 "fc leaves the identity absent@@$FC_@@out=\$({ : >\"\$R/etc/machine-id\" && chmod 0444 -- \"\$R/etc/machine-id\"; } 2>&1) || refuse@@out=\$(rm -f -- \"\$R/etc/machine-id\" 2>&1) || refuse@@finish-copy job: the machine identity after the cut"
 "I6 reads no unit file@@$C_@@weaver-web-gate-con@.service; do
    owned \"/etc/systemd/system/\$u\" root 644 file@@weaver-web-gate-con@.service; do
    :@@check-parts I6: no unit for admin-con is missing"
 "I6 reads no account in admin-con's unit@@$C_@@    one User 'User=weaver-admincon' ||@@    true ||@@check-parts I6: admin-con's unit running it as another account is missing"
 "I6 reads no group in admin-con's unit@@$C_@@    one Group 'Group=weaver-admincon' ||@@    true ||@@check-parts I6: admin-con's unit running it in another group is missing"
 "I6 reads no config path in admin-con's unit@@$C_@@    one ExecStart 'ExecStart=/[^ ]+ (.* )?--config@@    true || one ExecStart 'ExecStart=/[^ ]+ (.* )?--config@@check-parts I6: admin-con's unit reading the unescaped instance's config is missing"
 "I6 reads every section@@$C_@@service_lines() { awk '/^[[:space:]]*\\[/ { s = (\$0 ~ /^\\[Service\\][[:space:]]*\$/); next } s' \"\$1\"; }@@service_lines() { cat -- \"\$1\"; }@@check-parts I6: the account and group outside [Service] are missing"
 "I6 counts no assignment@@$C_@@[ \"\$(grep -cE \"^[[:space:]]*\$1[[:space:]]*=\" <<<\"\$svc\")\" = 1 ] && @@@@check-parts I6: a later assignment running admin-con as another account is missing"
 "I6 reads a prefixed command@@$C_@@'ExecStart=/[^ ]+ (.* )?--config@@'ExecStart=[^ ]+ (.* )?--config@@check-parts I6: a command with a prefix is missing"
 "I6 reads a continued line@@$C_@@    ! grep -qE '\\\\[[:space:]]*\$' -- \"\$R\$au\" || M+=(\"admin-con@@    true || M+=(\"admin-con@@check-parts I6: a continued line is missing"
 "I6 reads a DynamicUser@@$C_@@    ! grep -qE '^[[:space:]]*DynamicUser[[:space:]]*=' -- \"\$R\$au\" ||@@    true ||@@check-parts I6: DynamicUser is missing"
 "I6 reads nothing beside the unit@@$C_@@    unit_alone \"\$au\"@@    :@@check-parts I6: a drop-in folder of admin-con's unit is missing"
 "I6 reads no dash prefix@@$C_@@    while [[ \$n == *-* ]]; do n=\${n%-*}; dirs+=(\"\$n-.\$type.d\"); done@@    :@@check-parts I6: a drop-in folder of a dash prefix is missing"
 "I6 reads no system.control@@$C_@@UNIT_DIRS=\"/etc/systemd/system.control @@UNIT_DIRS=\"@@check-parts I6: admin-con's unit in system.control is missing"
 "I6 reads no instance's file@@$C_@@\"\$R\$d/\$stem\"\$any\".\$type\" \"\$R\$d/\$stem\"\$any\".\$type.d\"@@\"\$R\$d/\$stem.\$type\" \"\$R\$d/\$stem\"\$any\".\$type.d\"@@check-parts I6: a file of an instance of admin-con is missing"
 "I6 reads no instance's folder@@$C_@@\"\$R\$d/\$stem\"\$any\".\$type.d\" \"\${dirs@@\"\$R\$d/\$stem.\$type.d\" \"\${dirs@@check-parts I6: a drop-in folder for an instance of admin-con is missing"
 "I6 passes every service.d@@$C_@@\"\${dirs[@]/#/\$R\$d/}\" \"\$R\$d/\$type.d\"; do@@\"\${dirs[@]/#/\$R\$d/}\"; do@@check-parts I6 I11: a folder of every service's drop-ins outside /usr/lib is missing"
 "I6 reads no line of the distribution's drop-ins@@$C_@@                    [ -z \"\$k\" ] ||@@                    true ||@@check-parts I6 I11: the distribution's drop-in with a command before the service's is missing"
 "I6 takes a continued line in the distribution's drop-ins@@$C_@@TimeoutStopFailureMode=[a-z]+[[:space:]]*'@@TimeoutStopFailureMode=.*|abort'@@check-parts I6 I11: the distribution's drop-in with a continued line is missing"
 "I11 reads nothing beside the units@@$C_@@    unit_alone \"/etc/systemd/system/\$u\"@@    :@@check-parts I11: a drop-in folder of the service's unit is missing"
 "I11 takes a longer name for the service's@@$C_@@    [[ \$stem != *@ ]] || any='*'@@    any='*'@@check-parts I6 I11: the distribution's own drop-in: exit"
 "I11 takes a continued line@@$C_@@    ! grep -qE '\\\\[[:space:]]*\$' -- \"\$R\$au\" || M+=(\"\$au, with no@@    true || M+=(\"\$au, with no@@check-parts I11: a continued line in the service's unit is missing"
 "I6 reads the distribution's links@@$C_@@                    if [ ! -f \"\$f\" ] || [ -L \"\$f\" ]; then M+=@@                    if false; then M+=@@check-parts I6 I11: the distribution's drop-in that is not a plain file is missing"
 "I6 refuses the distribution's drop-ins@@$C_@@            if [ \"\${e#\"\$R\"}\" = \"/usr/lib/systemd/system/\$type.d\" ] && [ -d \"\$e\" ] && [ ! -L \"\$e\" ]; then@@            if false; then@@check-parts I6 I11: the distribution's own drop-in: exit"
 "I6 refuses no missing record@@$C_@@[ -s \"\$R\$CONNECTORS\" ] || M+=(\"the stack's record of the connectors, \$CONNECTORS\")
for u in weaver-web-admin-con@.service@@for u in weaver-web-admin-con@.service@@check-parts F1 I6: no record of the connectors is missing"
 "F1 refuses no missing record@@$C_@@[ -s \"\$R\$CONNECTORS\" ] || M+=(\"the stack's record of the connectors, \$CONNECTORS\")
for u in gate-con@@for u in gate-con@@check-parts F1 I6: no record of the connectors is missing"
 "I6 compares no unit@@$C_@@as_laid \"/etc/systemd/system/\$u\" ||@@true ||@@check-parts I6: a unit for admin-con that differs from this one is missing"
 "F1 compares no program@@$C_@@as_laid \"/opt/weaver-web/bin/\$u\" ||@@true ||@@check-parts F1: a connector that differs from the install's is missing"
 "I6 reads no gate-con unit@@$C_@@for u in weaver-web-admin-con@.service weaver-web-gate-con@.path weaver-web-gate-con@.service; do@@for u in weaver-web-admin-con@.service; do@@check-parts I6: no path unit for gate-con is missing"
 "I6 reads no instance of gate-con@@$C_@@    [ -z \"\$i\" ] || M+=(\"no instance of gate-con's units enabled before an agent is made, not \$i\")@@    :@@check-parts I6: an instance of gate-con's path unit enabled before an agent is made is missing"
 "I6 looks for no instance of gate-con's service@@$C_@@ -o -name 'weaver-web-gate-con@?*.service' \\)@@ \\)@@check-parts I6: an instance of gate-con's service enabled before an agent is made is missing"
 "C1 does not need the admin service's binary@@$C_@@weaver-loop-launch weaver-admin-service weaver-shell-con busybox; do@@weaver-loop-launch weaver-shell-con busybox; do@@check-parts C1: no weaver-admin-service is missing"
 "C1 does not need the loop launcher@@$C_@@weaver-state weaver-loop-launch weaver-admin-service@@weaver-state weaver-admin-service@@check-parts C1: no loop launcher is missing"
 "C1 does not need the tool shell-con@@$C_@@weaver-admin-service weaver-shell-con busybox; do@@weaver-admin-service busybox; do@@check-parts C1: no tool shell-con is missing"
 "C1 does not need the loop runner's file@@$C_@@for f in runner.py weaver_board.py grant; do@@for f in weaver_board.py grant; do@@check-parts C1: no loop runner is missing"
 "C1 does not need the loop grant@@$C_@@for f in runner.py weaver_board.py grant; do@@for f in runner.py weaver_board.py; do@@check-parts C1: no loop grant is missing"
 "C1 takes a pycache folder that holds a file@@$C_@@[ -z \"\$(ls -A -- \"\$R\$loop-pycache\" 2>/dev/null)\" ] || M+=@@true || M+=@@check-parts C1: a pycache folder that holds a file is missing"
 "C1 takes a grant with no interpreter@@$C_@@then M+=(\"the loop grant, naming an interpreter\")@@then :@@check-parts C1: a loop grant with no interpreter is missing"
 "C1 does not compare the interpreter's digest@@$C_@@ || [ \"\$(sha256sum <\"\$R\$path\" 2>/dev/null | cut -c1-64)\" != \"\$digest\" ]; then@@; then@@check-parts C1: a Python updated after the install is missing"
 "C1 does not read the grant's libraries@@$C_@@in execute | read) [ -f@@in execute) [ -f@@check-parts C1: a library the loop grant names and the image lacks is missing"
 "C1 does not read the grant's folders@@$C_@@ beneath) [ -d \"\$R\$path\" ] ;;@@ beneath) true ;;@@check-parts C1: a Python library folder the image lacks is missing"
 "D5 reads no weaver-admin account@@$C_@@sys_account weaver-admin
@@@@check-parts D5: no weaver-admin account is missing"
 "pairing/admin may be admin-con's@@$C_@@owned /etc/weaver-web/pairing/admin root 700@@owned /etc/weaver-web/pairing/admin weaver-admincon 700@@check-parts E: pairing/admin that is not root's is missing"
 "I12 reads one setting alone@@$C_@@for k in admin_space_left_action disk_full_action; do@@for k in admin_space_left_action; do@@check-parts I12: an auditd that suspends itself on a full disk"
 "I12 reads the first line of a name@@$C_@@\"\$R\$ac\" | tail -n 1)@@\"\$R\$ac\" | head -n 1)@@check-parts I12: a later line"
 "I12 reads a line auditd does not@@$C_@@        [ -z \"\$l\" ] || M+=(\"\$ac as auditd@@        true || M+=(\"\$ac as auditd@@check-parts I12: a line with no spaces"
 "I12 asks for no file@@$C_@@        M+=(\"the file \$ac\")@@        :@@check-parts I12: no settings for auditd"
 "I13 asks for no module@@$C_@@|| M+=(\"the SELinux module weaver, loaded\")@@|| :@@check-parts I13: no module of ours"
 "I13 takes a module that is switched off@@$C_@@ && [ ! -e \"\$R\$sm/disabled/weaver\" ]; }@@; }@@check-parts I13: a module that is switched off"
 "I13 lets a program have any label@@$C_@@        elif [ -n \"\$sh\" ] && [ \"\$sh\" != \"\$sw\" ]; then@@        elif false; then@@check-parts I13: a program with another label"
 "I13 reads no label the policy lacks@@$C_@@        if [ -z \"\$sw\" ]; then@@        if false; then@@check-parts I13: a loaded policy with no label"
 "I13 reads no connector@@$C_@@,busybox} weaver-web/bin/{gate-con,admin-con}; do@@,busybox}; do@@check-parts I13: a connector with another label"
 "I13 takes a temporary folder's label@@$C_@@/(tmp|unlabeled|@@/(unlabeled|@@check-parts I13: a library that kept"
 "I13 takes a file with no label@@$C_@@|^no-label\$/@@/@@check-parts I13: a file with no label"
 "I13 does not read the settings@@$C_@@    have=\$(labelled /etc/weaver) ||@@    have= ||@@check-parts I13: a setting of the agent's"
 "I13 does not say that the programs' labels are unread@@$C_@@(labelled /opt/weaver) || U+=@@(labelled /opt/weaver) || :; true || U+=@@check-parts I13: labels under /opt/weaver not read whole"
 "I13 does not say that the connectors' labels are unread@@$C_@@(labelled /opt/weaver-web) || U+=@@(labelled /opt/weaver-web) || :; true || U+=@@check-parts I13: labels under /opt/weaver-web not read whole"
 "I13 does not say that the settings' labels are unread@@$C_@@(labelled /etc/weaver) || U+=@@(labelled /etc/weaver) || :; true || U+=@@check-parts I13: labels under /etc/weaver not read whole"
 "a look that failed is an empty answer@@$C_@@U+=(\"\$what, a look that ended with exit status \$rc\")@@:@@check-parts I13: a look that failed: the label of"
 "the policy's list that is not read names no label@@$C_@@exit status \$?\"); listed=0; }@@exit status \$?\"); U=(); listed=1; }@@check-parts I13: a look that failed: the labels of"
 "finish drops what check-parts said beside a part@@$F_@@    sed 's/^/  /' <<<\"\$held\"
    also_said \"\$parts\"@@    sed 's/^/  /' <<<\"\$held\"@@finish: what check-parts said beside a part"
 "I11 reads no unit file@@$C_@@for u in weaver-admin.socket weaver-admin.service; do
    owned \"/etc/systemd/system/\$u\" root 644 file@@for u in weaver-admin.socket weaver-admin.service; do
    :@@check-parts I11: no socket unit for the weaver-admin service is missing"
 "I11 reads no ExecStart@@$C_@@    one ExecStart \"ExecStart=\$ADMIN_EXEC\" ||@@    true ||@@check-parts I11: a service unit whose ExecStart names another program is missing"
 "I11 takes a second ExecStart@@$C_@@[ \"\$(grep -cE \"^[[:space:]]*\$1[[:space:]]*=\" <<<\"\$svc\")\" = 1 ] && @@@@check-parts I11: a service unit with a second ExecStart is missing"
 "I11 reads no unit active@@$C_@@            [ \"\$a\" = active ] || M+=(\"\$u active, not \${a:-unread}\")@@            :@@check-parts I11: an inactive unit"
 "I11 asks active on any root@@$C_@@        if [ \"\$RUNNING\" = 1 ]; then
            a=@@        if true; then
            a=@@check-parts I11: active on the running machine"
 "I11 reads no unit's state@@$C_@@        [ \"\$s\" = enabled ] || M+=(\"\$u enabled, not \${s:-unread}\")@@        :@@check-parts I11: the service's socket not enabled is missing"
 "I6 reads no instance@@$C_@@    [ -z \"\$i\" ] || M+=(\"no instance of admin-con's unit enabled before the walk, not \$i\")@@    :@@check-parts I6: an instance of admin-con enabled before the walk is missing"
 "2.4 reads no key under /var@@$C_@@for d in / /root /home /var; do found@@for d in / /root /home; do found@@check-parts 2.4: a key under /var on its own filesystem"
 "2.4 reads no key under /home@@$C_@@for d in / /root /home /var; do found@@for d in / /root /var; do found@@check-parts 2.4: a key under /home on its own filesystem"
 "found reads a scan that did not finish as empty@@$C_@@printf '%s, which find could not read whole\\n' \"\$d\"@@:@@check-parts 2.4: a scan that did not finish"
 "seal takes a check-parts that stopped@@$S_@@    refuse \"check-parts did not run to its end@@    : \"check-parts did not run to its end@@seal: a check-parts that stopped"
 "finish removes the seed with its service running@@$F_@@[ \"\$rc\" = 0 ] || refuse \"systemd-random-seed@@[ \"\$rc\" = 0 ] || : \"systemd-random-seed@@finish: a random seed service that does not stop"
 "finish removes the journal with journald on /var@@$F_@@[ \"\$rc\" = 0 ] || refuse \"journalctl --relinquish-var@@[ \"\$rc\" = 0 ] || : \"journalctl --relinquish-var@@finish: a journal that does not move to /run"
 "finish reads a log scan that did not finish as empty@@$F_@@then stands+=(\"\$d, which find could not read whole\"); return 0; fi@@then return 0; fi@@finish: a log folder find cannot read whole"
 "fc job waits on a program that ignores TERM@@$FC_@@[ \"\$rc\" != 124 ] && [ \"\$rc\" != 137 ] || refuse@@[ \"\$rc\" != 124 ] || refuse@@dnf-killed"
 "A4 runs the image's program check@@$C_@@[ -f \"\$pcd/program_check.py\" ] || pcd=\$(dirname -- \"\$REPO\")@@pcd=\$R/opt/weaver/deploy@@check-parts A4: the image's program check ran"
 "finish takes a file changed after the seal@@$F_@@ok = d.hexdigest() == h@@ok = True@@finish: a file changed after the seal"
 "finish reads \\r as a backslash and r@@$F_@@, \"r\": \"\\\\r\" if tab else \"\\r\"}@@}@@finish: a carriage return in a name"
 "2.24 reads nothing in root's SSH folder@@$C_@@            k=\$(found \"\$h/.ssh\" -mindepth 1 -maxdepth 1)@@        k=@@check-parts 2.24: a key in root's SSH folder is missing"
 "2.24 takes root's SSH folder as a link@@$C_@@        elif [ -L \"\$R\$h/.ssh\" ]; then M+=@@        elif false; then M+=@@check-parts 2.24: root's SSH folder as a link is missing"
 "the cut leaves root's SSH folder@@$FC_@@    out=\$(rm -rf -- \"\$R\$h/.ssh\" 2>&1) || refuse \"\$h/.ssh could not be removed: \$(said \"\$out\" \"\$?\")\"@@    :@@finish-copy job: a whole copy"
 "the anchor check refuses no row@@tests/perturb-make.sh@@        print(\"STALE@@        bad -= 1; print(\"FINE@@perturb-make.sh: a row standing twice"

 "2.24 reads root's home alone@@$C_@@({ echo /root; awk -F:@@({ echo /root; true || awk -F:@@check-parts 2.24: a key in the SSH folder of the accounts whose home is / is missing"
 "the cut takes root's SSH folder alone@@$FC_@@    { echo /root; awk -F:@@    { echo /root; true || awk -F:@@finish-copy job: root's home holds"
 "plan takes an SSH folder that is a link@@$FC_@@        [ -L \"\$R\$h/.ssh\" ] || continue@@        continue@@finish-copy: root's SSH folder as a link is refused at plan"
 "2.25 reads root's home as kept@@$C_@@    [ -z \"\$k\" ] || M+=(\"nothing in /root but the skeleton@@    true || M+=(\"nothing in /root but the skeleton@@check-parts 2.25: gh's token in root's home is missing"
 "2.25 takes a skeleton name of any kind@@$C_@@-not -type f -o@@-false -o@@check-parts 2.25: a skeleton name in root's home that is a link is missing"
 "the cut keeps root's credentials@@$FC_@@    out=\$(rm -rf -- \"\$f\" 2>&1) || refuse \"\${f#\"\$R\"} could not be removed: \$(said \"\$out\" \"\$?\")\"@@    :@@finish-copy job: root's home holds"
 "the cut takes root's skeleton@@$FC_@@.bash_logout | .bash_profile | .bashrc | .cshrc | .tcshrc) [ -f \"\$f\" ] && [ ! -L \"\$f\" ] && continue ;;@@.bash_logout) continue ;;@@finish-copy job: root's home holds"
 "2.24 reads no home passwd does not name@@$C_@@    scan l /home/ -mindepth 1 -maxdepth 1@@    true l /home/ -mindepth 1 -maxdepth 1@@check-parts 2.24: a key in a home no account names is missing"
 "2.24 reads no hidden home@@$C_@@-printf '/home/%f\0' || rc=1@@-not -name '.*' -printf '/home/%f\0' || rc=1@@check-parts 2.24: a key in a hidden home no account names is missing"
 "2.24 reads a home that leads out of the root@@$C_@@        if outside \"\$h\"; then M+=@@        if false; then M+=@@check-parts 2.24: a home that leads out of the root read is missing"
 "fc takes a home no account names@@$FC_@@        refuse \"/home/\$d stands@@        continue; refuse \"/home/\$d stands@@finish-copy: a home no account names is refused at plan"
 "fc reads no hidden home@@$FC_@@    scan_sorted l /home/ -mindepth 1 -maxdepth 1 -print0@@    scan_sorted l /home/ -mindepth 1 -maxdepth 1 -not -name '.*' -print0@@finish-copy: a hidden home no account names is refused at start"
 "fc takes lost+found for a home@@$FC_@@        if [ \"\$d\" = lost+found ] && [ -d@@        if false && [ -d@@finish-copy plan: on a copy"
 "fc takes any lost+found@@$FC_@@            && [ \"\$(stat -c %u -- \"\$p\" 2>/dev/null)\" = 0 ] && [ \"\$(stat -c %a -- \"\$p\" 2>/dev/null)\" = 700 ]; then@@            ; then@@finish-copy: a lost+found open to others is no exemption"
 "fc takes lost+found of any owner@@$FC_@@ && [ \"\$(stat -c %u -- \"\$p\" 2>/dev/null)\" = 0 ] && [@@ && [@@finish-copy: a lost+found not root's is no exemption"
 "fc takes the preparing account's name for its home@@$FC_@@        for h in \"\${named[@]}\"; do@@        [ \"\$d\" = \"\$ACCOUNT\" ] && continue; for h in \"\${named[@]}\"; do@@finish-copy: the preparing account's name is no exemption where its home is another"
 "fc reads folders and links alone in /home@@$FC_@@    scan_sorted l /home/ -mindepth 1 -maxdepth 1 -print0@@    scan_sorted l /home/ -mindepth 1 -maxdepth 1 \\( -type d -o -type l \\) -print0@@finish-copy: a file in /home is refused"
 "the cut reads the homes once@@$FC_@@orphan_homes
ssh_links
kept_homes
skeleton_read@@kept_homes
skeleton_read@@finish-copy job: orphan-late refusing refuses before the cut"
 "the cut follows a home out of the copy@@$FC_@@        if outside \"\$h\"; then@@        if false; then@@finish-copy: a home that leads out of the copy is refused at plan"
 "2.25 reads dot-entries alone@@$C_@@    k=\$(found /root -mindepth 1 -maxdepth 1 -not -name .ssh@@    k=\$(found /root -mindepth 1 -maxdepth 1 -name '.*' -not -name .ssh@@check-parts 2.25: the installer's kickstart in root's home is missing"
 "2.25 takes a changed skeleton for rootfiles' copy@@$C_@@                    case \${flags:0:1}\${flags:2:1} in *[S5?]*) M+=@@                    case \${flags:0:1}\${flags:2:1} in *[X]*) M+=@@check-parts 2.25: root's .bashrc changed from rootfiles' copy is missing"
 "2.25 takes a skeleton with no rootfiles@@$C_@@M+=(\"/root/\$f as rootfiles laid it, but rootfiles is not installed\"); break@@break@@check-parts 2.25: root's skeleton with rootfiles not installed is missing"
 "2.25 reads root's home alone@@$C_@@        under_homes \"\$h\" || continue@@        continue@@check-parts 2.25: a credential in a kept home is missing"
 "2.25 takes a kept home's file by its name@@$C_@@        f) same_file \"\$h/\$rel\" \"/etc/skel/\$rel\" && continue ;;@@        f) [ -f \"\$R/etc/skel/\$rel\" ] && continue ;;@@check-parts 2.25: a skeleton file in a kept home changed from /etc/skel's is missing"
 "the cut keeps a changed skeleton file@@$FC_@@    out=\$(rm -f -- \"\$R\$f\" 2>&1) || refuse \"\$f could not be removed: \$(said \"\$out\" \"\$?\")\"@@    :@@finish-copy job: root's home holds"
 "fc reads no kept home's contents@@$FC_@@        [ -z \"\$e\" ] || refuse \"\$e stands, and it is no copy@@        true || refuse \"\$e stands, and it is no copy@@finish-copy: a kept home holding more than /etc/skel's copies is refused"
 "2.25 reads rpm -V's failure as unchanged@@$C_@@            if [ \"\$vr\" != 0 ] && { [ \"\$vr\" != 1 ] ||@@            if false && { [ \"\$vr\" != 1 ] ||@@check-parts 2.25: rpm -V failing"
 "2.25 reads a kept home's top alone@@$C_@@    scan l \"\$h/\" -mindepth 1 -printf@@    scan l \"\$h/\" -mindepth 1 -maxdepth 1 -printf@@check-parts 2.25: a file in a kept home's skeleton folder that /etc/skel lacks is missing"
 "2.25 passes over a home that is a link@@$C_@@        home_sound \"\$h\" || { M+=(@@        home_sound \"\$h\" || continue; true || { M+=(@@check-parts 2.25: a folder in /home that is a link no account names is missing"
 "plan does not read /etc/skel@@$FC_@@! rpm_db || ! command -v rpm >/dev/null || skel_verify
kept_homes@@kept_homes@@finish-copy: a changed /etc/skel is refused at plan"
 "2.24 reads a line break as two homes@@$C_@@*) M+=(\"no name in /home holding a line break\") ;;@@*) ;;@@check-parts 2.24: a name in /home holding a line break is missing"
 "2.25 takes any named home under /home@@$C_@@        home_sound \"\$h\" || { M+=(@@        true || { M+=(@@check-parts 2.25: a named home under /home that is a link is missing"
 "2.25 takes a home by its spelling alone@@$C_@@    [ \"\${h%/*}\" = /home ] && [ -d@@    [ -d@@check-parts 2.25: a named home spelled /home/../var is missing"
 "2.25 takes . and .. for names@@$C_@@    case \$n in \"\" | . | ..) return 1 ;; esac@@    case \$n in \"\") return 1 ;; esac@@check-parts 2.25: a named home spelled /home/. is missing"
 "2.25 reads histories at any depth@@$C_@@        case \$rel in */*) ;; .*history@@        case \$rel in .*history@@check-parts 2.25: a history below a kept home's top is missing"
 "2.25 reads /etc/skel unowned as owned@@$C_@@            if grep -qF -- \"is not owned by any package\" <<<\"\$v\"; then M+=@@            if false; then M+=@@check-parts 2.25: a file in /etc/skel no package owns is missing"
 "2.25 reads /etc/skel's changes as none@@$C_@@            [ -z \"\$c\" ] || { M+=(\"/etc/skel@@            true || { M+=(\"/etc/skel@@check-parts 2.25: a file in /etc/skel its package's record reads changed is missing"
 "2.25 reads rpm -Vf's failure as unchanged@@$C_@@            if [ \"\$vr\" != 1 ] || ! grep -qE '^([.SM5DLUGTP?]{9}|missing) ' <<<\"\$v\"; then
                U+=(\"/etc/skel@@            if false; then
                U+=(\"/etc/skel@@check-parts 2.25: rpm -V -f failing"
 "fc takes any named home under /home@@$FC_@@        home_sound \"\$h\" || refuse \"\$h, a home /etc/passwd names@@        true || refuse \"\$h, a home /etc/passwd names@@finish-copy: a named home that is a link is refused"
 "fc takes a home by its spelling alone@@$FC_@@    [ \"\${h%/*}\" = /home ] && [ -d@@    [ -d@@finish-copy: a home spelled /home/../var is refused"
 "fc takes . and .. for names@@$FC_@@    case \$n in \"\" | . | ..) return 1 ;; esac@@    case \$n in \"\") return 1 ;; esac@@finish-copy: a home spelled /home/. is refused"
 "fc takes the preparing account's home by its spelling@@$FC_@@home_sound \"\$HOME_OF\" \\@@true \\@@finish-copy: the preparing account's home spelled /home/.. is refused"
 "fc reads histories at any depth@@$FC_@@        case \$rel in */*) ;; .*history@@        case \$rel in .*history@@finish-copy: a history below a kept home's top is no exemption"
 "fc reads /etc/skel unowned as owned@@$FC_@@        if grep -qF -- \"is not owned by any package\" <<<\"\$v\"; then@@        if false; then@@finish-copy job: skel-unowned refusing refuses before the cut"
 "fc reads /etc/skel's changes as none@@$FC_@@            case \${flags:0:1}\${flags:2:1} in *[S5?]*)
                refuse \"/etc/skel@@            case \${flags:0:1}\${flags:2:1} in *[X]*)
                refuse \"/etc/skel@@finish-copy job: skel-changed refusing refuses before the cut"
 "fc reads rpm -Vf's failure as unchanged@@$FC_@@            || refuse \"rpm could not read /etc/skel@@            || true \"rpm could not read /etc/skel@@finish-copy job: skel-verify refusing refuses before the cut"
 "fc does not read /etc/skel@@$FC_@@skel_verify
parts_read \"\$CUT_PARTS\"@@parts_read \"\$CUT_PARTS\"@@finish-copy job: skel-late refusing refuses before the cut"
 "fc reads kept homes once@@$FC_@@kept_homes
skeleton_read@@skeleton_read@@finish-copy job: kept-extra refusing refuses before the cut"
 "the cut leaves an SSH folder it could not remove@@$FC_@@    out=\$(rm -rf -- \"\$R\$h/.ssh\" 2>&1) || refuse \"\$h/.ssh could not be removed: \$(said \"\$out\" \"\$?\")\"@@    rm -rf -- \"\$R\$h/.ssh\" 2>/dev/null@@finish-copy job: a failed removal (ssh)"
 "the cut leaves an entry of root's home it could not remove@@$FC_@@    out=\$(rm -rf -- \"\$f\" 2>&1) || refuse@@    rm -rf -- \"\$f\" 2>/dev/null || true@@finish-copy job: a failed removal (root)"
 "the cut leaves a skeleton file it could not remove@@$FC_@@    out=\$(rm -f -- \"\$R\$f\" 2>&1) || refuse \"\$f could not be removed@@    rm -f -- \"\$R\$f\" 2>/dev/null || true \"\$f could not be removed@@finish-copy job: a failed removal (skel)"
 "the cut keeps root's other files@@$FC_@@for f in \"\$R\"/root/* \"\$R\"/root/.[!.]*@@for f in \"\$R\"/root/.[!.]*@@finish-copy job: root's home holds"
 "fc's parts hold no 2.25@@$FC_@@2.21 2.22 2.23 2.24 2.25\"
# The parts the cut@@2.21 2.22 2.23 2.24\"
# The parts the cut@@finish-copy plan: on a copy"
 "2.25 takes a /root or /home that is a link@@$C_@@        [ ! -L \"\$R\$d\" ] || M+=(\"\$d a real folder, but it is a link@@        true || M+=(\"\$d a real folder, but it is a link@@check-parts 2.25: a /root that is a link is missing"
 "check-parts reads a sorted scan find did not finish as whole@@$C_@@ | LC_ALL=C sort -z); wait \$!@@ | LC_ALL=C sort -z); true@@check-parts 2.25: a /etc/skel scan that did not finish"
 "fc takes a /root or /home that is a link@@$FC_@@        [ ! -L \"\$R\$d\" ] || refuse \"\$d is a link@@        true || refuse \"\$d is a link@@finish-copy: a /root that is a link is refused before the cut"
 "fc reads a sorted scan find did not finish as whole@@$FC_@@ | LC_ALL=C sort -z); wait \$!@@ | LC_ALL=C sort -z); true@@finish-copy: a /etc/skel find cannot read whole is refused"
)
# One row for each report line: what the part's check found, and what it could not read,
# is dropped before it is told.
while IFS= read -r -d '' row; do P+=("$row"); done < <(python3 -I - "$ROOT/$C_" "$C_" <<'PYEOF'
import re, sys
path, rel = sys.argv[1:]
text = open(path).read()
groups = {"I5": "I5 2.15", "2.15": "I5 2.15", "H3": "H3 2.4 2.24"}
for line in text.split("\n"):
    m = re.match(r"^(\s*)report (\S+)(.*)$", line)
    if not m or text.count(line + "\n") != 1:
        continue
    ident = m.group(2)
    want = "check-parts %s:" % groups.get(ident, ident)
    new = "%sM=() U=(); report %s%s" % (m.group(1), ident, m.group(3))
    sys.stdout.write("what %s finds is dropped@@%s@@%s\n@@%s\n@@%s\0" % (ident, rel, line, new, want))
PYEOF
)
# **Every row's text to change stands once**, read as the run below reads it, in the file
# it perturbs, before any row runs: a row that matches nothing, or two places or more, is
# refused by name with its count, and no row runs. NAME checks that row alone, and a NAME
# no row has is refused, so a misspelled row never reads as checked.
# PERTURB_ANCHORS_ONLY=1 makes the check the whole run: 0 where every row stands once.
anchors() {
    local spec name rest rel old
    for spec in "${P[@]}"; do
        name=${spec%%@@*}; rest=${spec#*@@}; rel=${rest%%@@*}; rest=${rest#*@@}; old=${rest%%@@*}
        [ -z "$ONLY" ] || [ "$name" = "$ONLY" ] || continue
        printf '%s\0%s\0%s\0' "$name" "$rel" "$old"
    done | python3 -I -c '
import sys
f = sys.stdin.buffer.read().decode("utf-8", "surrogateescape").split("\0")[:-1]
root, bad, n = sys.argv[1], 0, 0
for name, rel, old in zip(f[0::3], f[1::3], f[2::3]):
    n += 1
    try:
        c = open(root + "/" + rel, encoding="utf-8", errors="surrogateescape").read().count(old)
    except OSError:
        c = "no file"
    if c != 1:
        bad += 1
        print("STALE    %s: its text to change stands %s times in %s" % (name, c, rel))
if sys.argv[2] and n == 0:
    bad += 1
    print("STALE    %s: no row has that name" % sys.argv[2])
print("== %d rows checked, %d refused" % (n, bad))
sys.exit(1 if bad else 0)
' "$ROOT" "$ONLY"
}
anchors_said=$(anchors); anchors_rc=$?
if [ "$anchors_rc" != 0 ] || [ -n "${PERTURB_ANCHORS_ONLY:-}" ]; then
    printf '%s\n' "$anchors_said"
    exit "$anchors_rc"
fi
# The rows this run takes. They run beside each other where JOBS is above 1 and there is
# more than one.
sel=()
for spec in "${P[@]}"; do
    [ -z "$ONLY" ] || [ "${spec%%@@*}" = "$ONLY" ] || continue
    sel+=("$spec")
done
runs=${#sel[@]}
width=$JOBS
beside=0; [ "$JOBS" -gt 1 ] && [ "$runs" -gt 1 ] && beside=1
# Row I says what it has to say in files of its own in D: I.out and I.err, what it prints,
# and I.is, how it came out, written last. cop[I] is its scratch copy, of[PID] the row a
# running job holds, and over[I] is set once row I has ended.
D= cop=() over=()
declare -A of=()
if ! mkdir -p -- "$ROOT/runs" || ! D=$(mktemp -d "$ROOT/runs/perturb-make-rows-XXXXXX") || [ -z "$D" ]; then
    echo "NOT RUN  every row: the run's scratch folder could not be made"
    echo "== $runs run, $runs missed or not run, 0 not judged"
    exit 1
fi

# row I: row I's run in its copy, as a job of its own.
row() {
    set +m
    local cap=$CAP i=$1 spec=${sel[$1]} C=${cop[$1]} name rest rel old new want rc out is=missed
    name=${spec%%@@*}; rest=${spec#*@@}; rel=${rest%%@@*}; rest=${rest#*@@}; old=${rest%%@@*}; rest=${rest#*@@}
    new=${rest%%@@*}; want=${rest#*@@}
    cp -rp "$ROOT"/{walk,tests,make} "$C/"
    if ! python3 -I - "$C/$rel" "$old" "$new" <<'PYEOF'
import sys
p, old, new = sys.argv[1:]
s = open(p).read()
if s.count(old) != 1:
    sys.exit("the text to change stands %d times in %s" % (s.count(old), p))
open(p, "w").write(s.replace(old, new))
PYEOF
    then echo "NOT RUN  $name"; rm -rf -- "$C"; echo notrun >"$D/$i.is"; return; fi
    [ "$beside" = 0 ] || cap=$CAP_BESIDE
    timeout "$cap" bash "$C/tests/test-make.sh" >"$C.out" 2>&1; rc=$?
    out=$(<"$C.out")
    # The match reads all its input: a grep -q that stops early can end the first grep by
    # SIGPIPE, which pipefail counts as no match.
    # Caught is the suite's own verdict: it ran to its summary and exited 1, so a run that
    # stopped is not counted as caught.
    # timeout exits 124 where the cap ended the suite. That row was not judged, so it is
    # neither caught nor missed, whatever the suite had printed by then.
    if [ "$rc" = 124 ]; then
        echo "NOT JUDGED   $name (the cap of $cap s ended it; its output kept in $C.out)"; is=capped
    elif [ "$want" = - ] && [ "$rc" = 0 ]; then
        echo "SOUND    $name: the suite passes in a copy"; rm -f -- "$C.out"; is=caught
    elif [ "$want" != - ] && [ "$rc" = 1 ] && grep -qE '^== [0-9]+ checks, [1-9][0-9]* wrong' <<<"$out" && grep -F "FAIL" <<<"$out" | grep -F -- "$want" >/dev/null; then
        echo "CAUGHT   $name: $(grep -F FAIL <<<"$out" | grep -F -- "$want" | head -n 1 | cut -c1-120)"; rm -f -- "$C.out"; is=caught
    else
        echo "MISSED   $name (exit $rc, its output kept in $C.out)"; grep -E '^(FAIL|==)' <<<"$out" | sed 's/^/         /'
    fi
    chmod -R u+rwX -- "$C" 2>/dev/null; rm -rf -- "$C"
    echo "$is" >"$D/$i.is"
}

# start I: row I's copy, made here so the driver knows it from the first, and its job, the
# leader of a process group of its own, so a terminal's interrupt reaches the driver alone.
start() {
    local i=$1
    # A row whose scratch folder cannot be made does not run, so nothing is copied or
    # changed outside it.
    if ! cop[i]=$(mktemp -d "$ROOT/runs/perturb-make-XXXXXX") || [ -z "${cop[i]}" ]; then
        echo "NOT RUN  ${sel[i]%%@@*}: its scratch folder could not be made" >"$D/$i.out"
        echo notrun >"$D/$i.is"; over[i]=1; return 1
    fi
    set -m
    row "$i" >"$D/$i.out" 2>"$D/$i.err" &
    set +m
    of[$!]=$i
}

# reap: the next row to end. One that ended without saying how it came out did not run.
reap() {
    local gone= i
    wait -n -p gone "${!of[@]}"
    i=${of[$gone]}; unset "of[$gone]"; over[i]=1
    [ -s "$D/$i.is" ] && return
    echo "NOT RUN  ${sel[i]%%@@*}: its run ended without a verdict" >>"$D/$i.out"
    echo notrun >"$D/$i.is"
    chmod -R u+rwX -- "${cop[i]}" 2>/dev/null; rm -rf -- "${cop[i]}"
}

# flush: print, in the rows' order, each row that has ended and has no row before it still
# to print. Beside other rows, one the cap ended is held for its run alone.
printed=0
flush() {
    while [ "$printed" -lt "$runs" ] && [ -n "${over[printed]:-}" ]; do
        [ "$beside" = 0 ] || [ "$(<"$D/$printed.is")" != capped ] || return 0
        [ ! -s "$D/$printed.err" ] || cat -- "$D/$printed.err" >&2
        cat -- "$D/$printed.out" || stop 141    # nothing reads the lines any more
        printed=$((printed + 1))
    done
}

# under: in UNDER, every process below this one, at any depth. A row's group is not enough:
# timeout takes the suite into a group of its own, and what a suite runs may start sessions.
under() {
    local f st p i
    local -A kids=()
    for f in /proc/[0-9]*/stat; do
        read -r st 2>/dev/null <"$f" || continue
        p=${f#/proc/}; st=${st##*) }; st=${st#* }
        kids[${st%% *}]+=" ${p%/stat}"
    done
    UNDER=(${kids[$$]:-})
    for ((i = 0; i < ${#UNDER[@]}; i++)); do UNDER+=(${kids[${UNDER[i]}]:-}); done
}
# runs_still PID: PID names a process that has not ended. A zombie has.
runs_still() { local st; read -r st 2>/dev/null <"/proc/$1/stat" || return 1; st=${st##*) }; [ "${st%% *}" != Z ]; }
# stop STATUS: at a signal, every row that runs is ended and its copy removed. The tree is
# held still while it is read, so none starts a process that the reading misses. Each
# process is then asked to end, so a suite removes what it made, and one still running five
# seconds later is killed. One that had left the driver's tree is found by the copy's path.
stop() {
    trap '' HUP INT TERM PIPE
    local p i k held=0 left
    under
    while [ "${#UNDER[@]}" -gt "$held" ]; do
        held=${#UNDER[@]}
        kill -STOP "${UNDER[@]}" 2>/dev/null
        under
    done
    left=("${UNDER[@]}")
    if [ "${#left[@]}" -gt 0 ]; then
        kill -TERM "${left[@]}" 2>/dev/null
        # The deepest go on first: a process whose parent ends while it is still stopped
        # is hung up by the kernel, and could not remove what it made.
        for ((i = ${#left[@]} - 1; i >= 0; i--)); do kill -CONT "${left[i]}" 2>/dev/null; done
    fi
    for ((k = 0; k < 50; k++)); do
        for p in "${left[@]}"; do ! runs_still "$p" || break; p=; done
        [ -n "${p:-}" ] || break
        sleep 0.1
    done
    under
    for p in "${left[@]}" "${UNDER[@]}"; do ! runs_still "$p" || kill -KILL "$p" 2>/dev/null; done
    for i in "${!cop[@]}"; do
        [ -n "${cop[i]}" ] && [ ! -s "$D/$i.is" ] || continue
        pkill -KILL -f -- "${cop[i]}/"
        chmod -R u+rwX -- "${cop[i]}" 2>/dev/null; rm -rf -- "${cop[i]}" "${cop[i]}.out"
    done
    rm -rf -- "$D"
    exit "$1"
}
trap 'stop 129' HUP; trap 'stop 130' INT; trap 'stop 143' TERM; trap 'stop 141' PIPE

next=0
while [ "$next" -lt "$runs" ] || [ "${#of[@]}" -gt 0 ]; do
    while [ "$next" -lt "$runs" ] && [ "${#of[@]}" -lt "$width" ]; do
        start "$next"
        next=$((next + 1))
    done
    [ "${#of[@]}" = 0 ] || reap
    flush
done
# A row the cap ended beside others runs once more, alone, and that run is its verdict: the
# load of the others can carry a slow row past the cap.
if [ "$beside" = 1 ]; then
    beside=0 again=()
    for ((i = 0; i < runs; i++)); do
        [ "$(<"$D/$i.is")" != capped ] || { again+=("$i"); over[i]=; }
    done
    for i in "${again[@]}"; do
        rm -f -- "$D/$i.is" "${cop[i]}.out"
        ! start "$i" || reap
        sed -i '1s/$/ [run again alone: the cap ended it beside other rows]/' "$D/$i.out"
        flush
    done
fi
fails=0 unjudged=0
for ((i = 0; i < runs; i++)); do
    case $(<"$D/$i.is") in
        caught) ;;
        capped) unjudged=$((unjudged + 1)) ;;
        *) fails=$((fails + 1)) ;;
    esac
done
rm -rf -- "$D"
[ "$runs" -gt 0 ] || { echo "NOT RUN  no row is named $ONLY"; fails=$((fails + 1)); }
echo "== $runs run, $fails missed or not run, $unjudged not judged"
[ "$fails" = 0 ] && [ "$unjudged" = 0 ]
