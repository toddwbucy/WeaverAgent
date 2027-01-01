#!/usr/bin/env bash
# perturb-walk.sh [NAME]: each property the walk's tests claim, removed in a
# scratch copy of the walk, must make test-walk.sh fail on the check that names it. NAME
# runs the row of that exact name alone, never every row whose name holds it.
# A test that passes either way is not a test. The walk itself is not touched, and
# each copy is removed after.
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
# The seconds one row's run of the suite may take: about twice a whole run on a machine
# doing nothing else.
CAP=1200
# And beside other rows. There a row waits for the processor, and the cap is for one that hangs.
CAP_BESIDE=2700
ROOT=$(dirname -- "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")")
F=walk/weaver-setup
# Fields: name @@ file @@ text to change @@ its replacement @@ the FAIL text that must appear.
# A row whose FAIL text is - plants nothing, its replacement being the text itself, and the
# suite must pass: a copy that fails by itself would make other rows read as caught.
P=(
 "nothing is planted@@$F@@# Target: the WeaverTools appliance made from Fedora 45, and its making on our build VM,@@# Target: the WeaverTools appliance made from Fedora 45, and its making on our build VM,@@-"
 "the system's own disk is not told apart@@$F@@        if [ \"\${D_STATUS[\$i]}\" = system ]; then@@        if false; then@@W4: the system's own disk is offered as a folder"
 "the state disk is not told apart for the models@@$F@@        if [ -n \"\$other\" ] && [@@        if false && [@@W4: the state disk picked for the models holds them in a folder"
 "a disk with a mounted partition is taken@@$F@@        if [ \"\${D_STATUS[\$i]}\" = inuse ]; then@@        if false; then@@a disk with a mounted partition is refused"
 "erasing needs no typed name@@$F@@    if [ \"\$REPLY\" != \"\${D_NAME[\$i]}\" ] && [ \"\$REPLY\" != \"\${D_PATH[\$i]}\" ]; then@@    if false; then@@erasing needs the typed name"
 "the agent's folder is not named before an erase@@$F@@        warn_agents \"\$i\"
@@@@erasing a disk that holds an agent's folder says whose, for the state disk"
 "a name outside the grammar is shown@@$F@@        if [[ \$n =~ ^[A-Za-z0-9_-]{1,64}\$ ]] && [@@        if [@@a name outside the grammar is not shown"
 "a kept state disk needs no agent's folder@@$F@@            if [ \"\$role\" = state ] && [ -z \"\$formatted_here\" ] && ! has_agent_folder \"\$i\"; then@@            if false; then@@without an agent's folder is refused"
 "a small state disk is not warned of@@$F@@        if [ \"\$role\" = state ] && [ \"\${D_SIZE[\$i]}\" -lt@@        if false && [ \"\${D_SIZE[\$i]}\" -lt@@W4: a state disk below 10 GiB is a warning"
 "a half-done machine starts over@@$F@@    if ! disk_done \"\$role\"; then choose_disk \"\$role\" \"\$role\"@@    if true; then choose_disk \"\$role\" \"\$role\"@@resumes at the first step whose result is absent"
 "the second run goes on under stop@@$F@@        say \"Setup runs once on a paired machine, so it stops here.\"; exit 0 ;;@@        ;;@@the second run says so and stops"
 "the lock holds nothing@@$F@@    flock -n 9 ||@@    true ||@@the lock holds a second walk out"
 "an empty setting does not stop the start@@$F@@    if [ \"\${#empty[@]}\" -gt 0 ]; then@@    if false; then@@an empty setting stops the start"
 "the walk runs without a terminal@@$F@@    *) refuse \"Setup asks questions, so it needs a terminal.\"@@    *) : \"Setup asks questions, so it needs a terminal.\"@@the walk refuses without a terminal"
 "an SSH login's terminal is refused@@$F@@/dev/console | /dev/pts/[0-9]*) ;;@@/dev/console) ;;@@the walk runs over SSH"
 "fstab lines lose nofail@@$F@@    else echo defaults,nofail
@@    else echo defaults
@@fstab lines (nofail)"
 "root's walk takes an account@@$F@@        if [ \"\$uid\" != 0 ] || { [ -n \"\${SUDO_USER:-}\" ] && [ \"\$SUDO_USER\" != root ]; }; then@@        if false; then@@root's walk refuses an account"
 "a filled disk is not shown before erasing@@$F@@    if [ \"\${D_FS[\$i]}\" != - ] || [ \"\${D_DETAIL[\$i]}\" != - ]; then@@    if false; then@@a disk holding partitions is shown first"
 "the route is not checked@@$F@@        route_ok \"\$h\" || continue@@        :@@an address reached through another card than the management plane's is refused"
 "only a name's first address is checked@@$F@@    for x in \$addrs; do@@    for x in \${addrs%%[[:space:]]*}; do@@every address a name gives is checked"
 "this machine's own address is called@@$F@@        if [ \"\$kind\" = local ]; then@@        if false; then@@this machine's own address are each refused"
 "the other family is not refused by name@@$F@@        if { [ \"\$fam\" = 4 ] && [[ \$a == *:* ]]; } || { [ \"\$fam\" = 6 ] && [[ \$a != *:* ]]; }; then@@        if false; then@@this machine's own address are each refused"
 "the port is asked though pasted@@$F@@    while [ -z \"\$p\" ]; do@@    p=; while [ -z \"\$p\" ]; do@@an address and port pasted in one piece asks no port"
 "an IPv6 entry loses its brackets@@$F@@    case \$ADDR in *:*) CONSOLE=\"[\$ADDR]:\$PORT\" ;; *) CONSOLE=\"\$ADDR:\$PORT\" ;; esac@@    CONSOLE=\"\$ADDR:\$PORT\"@@an IPv6 call: dialed"
 "the call leaves from any address@@$F@@        --local-address \"\$MADDR\" --admin-request@@        --admin-request@@W7: the call's address, source or box"
 "the survey file is not carried@@$F@@ --box \"\$BOX\" \\
        --report \"\$SURVEY_FILE\")@@ --box \"\$BOX\" \\
        --report \"\$EXCHANGE/survey.json\")@@the report the call carried"
 "local_address is not written@@$F@@facts = {\"local_address\": address, \"admin_socket\": socket, \"models_dir\": models}@@facts = {\"admin_socket\": socket, \"models_dir\": models}@@W7: local_address and admin_socket in admin-con's config"
 "admin_socket is not written@@$F@@facts = {\"local_address\": address, \"admin_socket\": socket, \"models_dir\": models}@@facts = {\"local_address\": address, \"models_dir\": models}@@W7: local_address and admin_socket in admin-con's config"
 "a code entered wrong three times stops@@$F@@            code_missed) new_code \"The code was entered wrong three times, so it no longer works.\" ;;
@@@@a code entered wrong three times offers a new one"
 "code_missed is read as other@@walk/read-lines.py@@             \"no_report\", \"code_missed\", \"report_refused\", \"format_refused\"},@@             \"no_report\", \"report_refused\", \"format_refused\"},@@a code entered wrong three times offers a new one"
 "the code screen leaves out Weaver Web's fingerprint@@$F@@    blank; grouped \"\$fp\"
@@@@the code screen shows Weaver Web's fingerprint whole"
 "Weaver Web's fingerprint is not logged@@$F@@    printf \"Weaver Web's fingerprint, as the call saw it: %s\\n\" \"\$fp\" >>\"\$LOGS/pair.log\"
@@@@Weaver Web's fingerprint goes to the log"
 "the name is asked before the address@@$F@@    ask_where
    ask_box
    if@@    ask_box
    ask_where
    if@@Weaver Web's address is asked first, then the name, then the call"
 "gate-con makes its key in the walk@@$F@@    make_request admin-con weaver-admincon admin
    say@@    make_request gate-con weaver-gatecon gate
    make_request admin-con weaver-admincon admin
    say@@gate-con was called in the walk"
 "W0 stays off over SSH@@walk/setup-prompt.sh@@/dev/console | /dev/pts/[0-9]*) ;;@@/dev/console) ;;@@W0: the prompt shows over SSH"
 "an address on record but gone is kept@@$F@@        addr_index \"\$(rec_get \"\$STATE/planes\" \"\$k\")\" \"\$(rec_get \"\$STATE/planes\" \"\${k}_card\")\" >/dev/null || return 1@@        :@@W6: a plane's address gone from its card before the survey is refused"
 "no card passes@@$F@@    [ \"\$n\" -gt 0 ] || refuse@@    true || refuse@@no card is refused"
 "a card of any kind passes@@$F@@        case \" \$CARD_CAPS \" in *\" \$cap \"*) ;; *) bad+=(\"\$name\") ;; esac@@        :@@a card the engine is not built for is refused"
 "a driver not loaded passes@@$F@@    if [ ! -d \"\$R/sys/module/nvidia\" ]; then@@    if false; then@@the driver not loaded is refused"
 "a place through a link is taken@@$F@@        if [ -L \"\$R\$part\" ]; then@@        if false; then@@a place through a link is refused"
 "a place that is not empty is taken@@$F@@        [ -z \"\$(ls -A -- \"\$R\$p\" 2>/dev/null)\" ] ||@@        true ||@@a place that is not empty is refused"
 "nested places are taken@@$F@@        case \$p/ in \"\$other\"/*)@@        case \$p/ in NEVER/*)@@the models place inside the state place is refused"
 "one spare disk is not said@@$F@@    1) say \"This machine has one disk besides@@    1) true \"This machine has one disk besides@@W4: with one spare disk, one use goes in a folder"
 "a place an account owns is taken@@$F@@        if [ \"\$(stat -c %u -- \"\$R\$part\" 2>/dev/null)\" != 0 ]; then echo@@        if false; then echo@@a place an account owns is refused"
 "a printed sentence says laid@@$F@@blank; say \"The disks were set up before.@@blank; say \"The disks were laid before.@@lay, laid or laying printed"
 "the walk starts without its list of cards@@$F@@    if [ -z \"\$CARD_CAPS\" ]; then@@    if false; then@@without the list of cards the walk does not start"
 "the walk keeps a list of cards of its own@@$F@@        done <\"\$CARDS_FILE\"@@        done <\"\$CARDS_FILE\"; CARD_CAPS=\"8.6 8.9 12.0 12.1\"@@the card is judged by the list the file holds"
 "a kept models disk hides its free space@@$F@@                if [ -n \"\$free\" ]; then say@@                if false; then say@@a kept models disk shows its free space"
 "swap is printed as a mount@@walk/read-disks.py@@            elif swap:
                detail = \"in use as swap\"
@@@@a disk with active swap is in use, and said to be so"
 "a mount two levels down is missed@@walk/read-disks.py@@        out.extend(mounts(child))@@        out.extend(m for m in (child.get(\"mountpoints\") or []) if m)@@a disk mounted two levels down is in use"
 "root reads what the console sent@@$F@@checked() { as_fed nobody /usr/bin/python3 -I@@checked() { /usr/bin/python3 -I@@what the console sent is read as nobody"
 "the configs move before paired@@$F@@        pair_once
        set -- \$OUTCOME@@        mkdir -p -- \"\$CONNECTORS/\$BOX\"; move_config admin-con admin \"\$BOX\"
        pair_once
        set -- \$OUTCOME@@on a refused pairing the key stays where it was made"
 "an expired code offers no new one@@$F@@    ask \"Press Enter for a new code, or type stop:\"@@    refuse \"The code expired.\" \"Type weaver-setup.\"@@an expired code offers a new one"
 "a value outside its grammar reaches root@@walk/read-lines.py@@AGENT = re.compile(r\"[A-Za-z0-9_-]{1,255}\")@@AGENT = re.compile(r\".{1,255}\")@@an agent name outside its grammar never reaches root"
 "an unknown pairing is taken unconfirmed@@$F@@            if [ \"\$REPLY\" = yes ]; then@@            if true; then@@an unknown pairing the person does not confirm is paired again"
 "a config is copied, not renamed@@$F@@chmod 0640 -- \"\$tmp\" && mv -T -- \"\$tmp\" \"\$to\"@@chmod 0640 -- \"\$tmp\" && cp -- \"\$tmp\" \"\$to\"@@W7: the config's laying"
 "the code is shown in one run@@$F@@    blank; say \"      \${code:0:5} \${code:5:5}\"@@    blank; say \"      \$code\"@@the clean pass runs from start to end"
 "a fingerprint row is printed twice@@$F@@for i in 0 16 32 48; do@@for i in 0 16 16 48; do@@the fingerprint is shown whole"
 "two fingerprint rows are swapped@@$F@@for i in 0 16 32 48; do@@for i in 16 0 32 48; do@@the fingerprint is shown whole"
 "the last line joins two sentences with a semicolon@@$F@@Setup brings neither, and loads nothing.@@Setup brings neither; and loads nothing.@@a printed line holds a semicolon"
 "the reader is not tried at the start@@$F@@    if [ \"\$out\" != expired ]; then@@    if false; then@@a reader nobody cannot read stops the start"
 "an account of any shape passes@@$F@@        elif [ \"\$a\" != nobody ] && ! shaped \"\$a\"; then@@        elif false; then@@an account with a login shell stops the start"
 "an account above the system range passes@@$F@@[ \"\$uid\" -lt \"\$uid_min\" ] || return 1@@true || return 1@@an account above the system range stops the start"
 "an account whose group has a member passes@@$F@@    [ \"\$gname\" = \"\$a\" ] && [ -z \"\$gmem\" ]@@    [ \"\$gname\" = \"\$a\" ]@@an account whose group has a member stops the start"
 "a folder's owner is not read@@$F@@= \"\$uid\" ] || ok=@@= \"\$uid\" ] || :@@a pairing folder with the wrong owner stops the start"
 "a folder's mode is not read@@$F@@= \"\$mode\" ] || ok=@@= \"\$mode\" ] || :@@a pairing folder with the wrong mode stops the start"
 "a folder on another disk passes@@$F@@[ \"\$(stat -c %d -- \"\$p\" 2>/dev/null)\" != \"\$dev\" ]; then@@false; then@@a pairing folder on another disk stops the start"
 "a missing program passes@@$F@@        command -v \"\$p\" >/dev/null 2>&1 || missing+=(\"the program \$p\")@@        :@@a missing program stops the start"
 "the agent's programs are not looked for@@$F@@    [ -d \"\$STACK_DIR\" ] && [ ! -L \"\$STACK_DIR\" ] || return 1@@    [ -d \"\$STACK_DIR\" ] || return 0@@without the agent's programs the walk does not start"
 "a program the list names is not looked for@@$F@@        *-binary) [ -x \"\$R\$v\" ] || return 1 ;;@@        *-binary) : ;;@@a program the list names but lacks stops the start"
 "W0 prompts on a paired machine@@walk/setup-prompt.sh@@    [ -f \"\${WALK_ROOT:-}/var/lib/weaver-setup/paired\" ] && return 0@@    :@@W0: a prompt on a paired machine"
 "root's SSH keys come back@@$F@@    say \"The survey of this machine, \${SURVEY_FILE#\"\$R\"}, reached Weaver Web with the pairing.\"@@    say \"The survey of this machine, \${SURVEY_FILE#\"\$R\"}, reached Weaver Web with the pairing.\"; mkdir -p \"\$R/root/.ssh\"@@root's SSH keys were written"
 "the address lines show an address of any scope@@walk/address-issue@@        if i.get(\"scope\") != \"global\" or any(@@        if any(@@with no address of global scope on a card that is up"
 "the address lines show a tentative or deprecated address@@walk/address-issue@@(\"deprecated\", \"tentative\", \"dadfailed\")@@(\"dadfailed\",)@@Issue: with no address of global scope"
 "the address lines show a card that is down@@walk/address-issue@@    if c.get(\"operstate\") != \"UP\" or c.get@@    if c.get@@Issue: with no address of global scope"
 "the address lines answer every action@@walk/address-issue@@case \${2:-} in up | down | dhcp4-change | dhcp6-change | boot) ;; *) exit 0 ;; esac@@:@@Issue: another action writes nothing"
 "the address lines write nothing at boot@@walk/address-issue@@| dhcp6-change | boot) ;;@@| dhcp6-change) ;;@@Issue: at boot, with no card up"
 "the unit runs the script for another action@@walk/weaver-address-issue.service@@ExecStart=/usr/bin/bash /etc/NetworkManager/dispatcher.d/50-weaver-address - boot@@ExecStart=/usr/bin/bash /etc/NetworkManager/dispatcher.d/50-weaver-address - up@@Issue: the unit's lines"
 "the unit executes the script itself, which SELinux refuses@@walk/weaver-address-issue.service@@ExecStart=/usr/bin/bash /etc/@@ExecStart=/etc/@@Issue: the unit's lines"
 "the unit runs after NetworkManager may@@walk/weaver-address-issue.service@@Before=getty-pre.target NetworkManager.service@@Before=getty-pre.target@@Issue: the unit's lines"
 "the unit runs after the logins may@@walk/weaver-address-issue.service@@Before=getty-pre.target NetworkManager.service@@Before=getty.target NetworkManager.service@@Issue: the unit's lines"
 "the unit wants no getty-pre.target@@walk/weaver-address-issue.service@@Wants=getty-pre.target
@@@@Issue: the unit's lines"
 "the unit is not a oneshot@@walk/weaver-address-issue.service@@Type=oneshot@@Type=simple@@Issue: the unit's lines"
 "the unit is wanted by nothing@@walk/weaver-address-issue.service@@WantedBy=multi-user.target@@WantedBy=@@Issue: the unit's lines"
 "the address lines ignore a paired machine@@walk/address-issue@@[ -f \"\$R/var/lib/weaver-setup/paired\" ] && paired=yes@@:@@Issue: on a paired machine it gives the login alone"
 "the address lines leave agetty as it was@@walk/address-issue@@    agetty --reload >/dev/null 2>&1 || true@@    true@@issue: the file's mode, a leftover, or agetty"
 "the survey file is written in place@@$F@@    if ! as nobody \"\$SURVEY\" \"\${SURVEY_ARGS[@]}\" >\"\$tmp\" 2>>\"\$LOGS/survey.log\"@@    if ! as nobody \"\$SURVEY\" \"\${SURVEY_ARGS[@]}\" 2>>\"\$LOGS/survey.log\" | tee \"\$SURVEY_FILE\" >\"\$tmp\"@@a failed survey changed the survey file"
 "the survey file is not made root's@@$F@@    chown 0:0 -- \"\$tmp\" && chmod 0644@@    chmod 0644@@the survey file, its owner or its mode"
 "the survey file keeps mktemp's mode@@$F@@    chown 0:0 -- \"\$tmp\" && chmod 0644 -- \"\$tmp\" && mv@@    chown 0:0 -- \"\$tmp\" && mv@@the survey file, its owner or its mode"
 "a failed survey leaves its file beside@@$F@@        rm -f -- \"\$tmp\"
        refuse \"The survey of this machine did not finish.\"@@        refuse \"The survey of this machine did not finish.\"@@a failed survey changed the survey file or left a file beside it"
 "the call carries a drives report@@$F@@        --report \"\$SURVEY_FILE\")@@        --report \"\$SURVEY_FILE\" --drives-report \"\$SURVEY_FILE\")@@a drives report or a copy of a report"
 "the survey runs with no planes@@$F@@ --planes \"\$(rec_get \"\$STATE/planes\" layout)\")@@)@@the survey's run"
 "frame_refused takes the last branch@@$F@@            frame_refused) refuse@@            frame_refused_not) refuse@@frame_refused says Weaver Web did not take the call as a pairing"
 "format_refused takes the last branch@@$F@@            format_refused) refuse@@            format_refused_not) refuse@@format_refused says no survey version it reads was found"
 "a taken name offers the retire again@@$F@@\"Another name for the agent or for this machine is enough. @@\"Retire that agent on Weaver Web's register page. @@box_and_name_live's next step"
 "frame_refused is read as other@@walk/read-lines.py@@\"request_refused\", \"frame_refused\",@@\"request_refused\",@@frame_refused says Weaver Web did not take the call as a pairing"
 "format_refused is read as other@@walk/read-lines.py@@\"report_refused\", \"format_refused\"},@@\"report_refused\"},@@format_refused says no survey version it reads was found"
 "the last branch is gone@@$F@@            *) refuse \"Weaver Web refused the pairing.\"@@            nothing_known) refuse \"Weaver Web refused the pairing.\"@@a word the walk does not know, code_misses among them, takes the last branch"
 "the button comes before the code@@$F@@    blank; say \"      \${code:0:5} \${code:5:5}\"
    blank; say \"Then press \\\"\$PAGE_ACTION\\\".\"@@    blank; say \"Then press \\\"\$PAGE_ACTION\\\".\"
    blank; say \"      \${code:0:5} \${code:5:5}\"@@W7: the code screen's order"
 "a file that differs passes@@walk/read-lines.py@@        if want != got:
@@        if False:
@@a program that differs from the MANIFEST is refused"
 "a file the MANIFEST lacks passes@@walk/read-lines.py@@            say(\"unlisted\", name)
@@@@a file the MANIFEST does not list is refused"
 "the libraries are not checked@@walk/read-lines.py@@        compare([(f, None) for f in list_libraries(root, ldd, folder, matched, record_real, say)])@@        list_libraries(root, ldd, folder, matched, record_real, say)@@a library that differs is refused"
 "a library not found passes@@walk/read-lines.py@@                say(\"unfound\", lib, LIBRARY)@@                pass@@a library a program needs and lacks is refused"
 "the programs the walk calls are not checked@@$F@@    for p in \$PROGRAMS bash nvidia-smi mokutil; do
        v=@@    for p in; do
        v=@@a program the walk calls that differs is refused"
 "the agent's programs are not checked@@$F@@    for k in worker-binary spu-binary gate-binary; do stack+=@@    for k in; do stack+=@@a program that differs from the MANIFEST is refused"
 "the stamp is not checked@@$F@@    [ -n \"\$UNSEALED\" ] || files+=(\"\$STAMP\")@@    true || files+=(\"\$STAMP\")@@without the appliance's stamp the walk does not start"
 "the files are checked as root@@$F@@| checked manifest \"\$R\" \"\$MANIFEST\"@@| /usr/bin/python3 -I \"\$HERE/read-lines.py\" manifest \"\$R\" \"\$MANIFEST\"@@the check of the files as nobody"
 "the files are not checked@@$F@@    heading \"This machine\"
    check_files
@@    heading \"This machine\"
@@a program that differs from the MANIFEST is refused"
 "every file not as made is shown@@$F@@        if [ \"\$shown\" -lt 10 ]; then@@        if true; then@@many files not as made"
 "a MANIFEST that cannot be read passes@@$F@@    nomanifest)
@@    nomanifest_not)
@@without the appliance's MANIFEST the walk does not start"
 "the second run writes the survey file again@@$F@@        do_network; do_card; compare_survey@@        do_network; do_card; do_survey; compare_survey@@the second run wrote the survey file again"
 "the second run finds every machine the same@@walk/read-lines.py@@    emit(*([\"differs\"] + what if what else [\"same\"]))@@    emit(\"same\")@@where the machine differs from its survey file"
 "the second run does not compare@@$F@@        do_network; do_card; compare_survey@@        do_network; do_card@@the second run compares the machine with its survey file"
 "a drive not mounted names every member@@walk/read-lines.py@@        keys = (\"mounted\",) if differ(a.get(\"mounted\"), b.get(\"mounted\")) else DRIVE_MEMBERS@@        keys = DRIVE_MEMBERS@@a drive not mounted now is named as such"
 "a paired machine with no survey file is given one@@$F@@    if [ \"\$out\" = nofile ]; then
        say@@    if [ \"\$out\" = nofile ]; then
        do_survey; say@@the second run wrote a survey file, or did not survey"
 "a library is named once for each program that lacks it@@walk/read-lines.py@@            if lib not in unfound:@@            if True:@@a library two programs lack, named more than once"
 "a program whose libraries do not load passes@@walk/read-lines.py@@said[:400]))
        return None@@said[:400]))
        return found, missing@@a program whose libraries do not load is refused"
 "a script is taken for a program that does not load@@walk/read-lines.py@@        if not p.stdout and err[-1] == LDD_STATIC:@@        if False:@@the clean pass runs from start to end"
 "a card gone is not named@@$F@@    if [ -z \"\$st\" ]; then say \"The \$plane plane's card, \$card, is gone from this machine.\"@@    if false; then :@@a recorded card that is gone is named"
 "a card down passes@@$F@@    elif [ \"\$st\" != up ]; then say@@    elif false; then say@@a recorded address on a card that is down is named"
 "an address gone passes@@$F@@    elif [ -z \"\$mine\" ]; then say@@    elif false; then say@@a recorded address gone from its card is named"
 "another prefix length passes@@$F@@    elif [ \"\$mine\" != \"\$rec\" ]; then say@@    elif false; then say@@a recorded address with another prefix length is named"
 "the rest is taken as compared@@$F@@    if [ \"\$out\" = unread ]; then
        say \"The survey does not finish@@    if false; then
        say \"The survey does not finish@@a recorded address gone from its card is named"
 "the network is said as needed after a plane differs@@$F@@        if [ -n \"\$PLANES_DIFFER\" ]; then blank;@@        if false; then blank;@@a recorded address gone from its card is named"
 "free space is compared again@@walk/read-lines.py@@DRIVE_MEMBERS = (\"mounted\", \"label\", \"filesystem\", \"bytes\", \"project_quota\")@@DRIVE_MEMBERS = (\"mounted\", \"label\", \"filesystem\", \"bytes\", \"free_bytes\", \"project_quota\")@@names what differs, never the free space"
 "the list of cards is not checked@@$F@@ \"\$SURVEY\" \"\$CARDS_FILE\" \"\$LIBRARY_PATH\")@@ \"\$SURVEY\" \"\$LIBRARY_PATH\")@@a list of cards that differs is refused"
 "the programs beside the worker are not checked@@$F@@    for p in weaver-admin weaver-state; do stack+=@@    for p in; do stack+=@@a program beside the worker that differs is refused"
 "a button's name is typed in place@@$F@@press \\\"\$PAGE_BUILD\\\" there again@@press \\\"Build it\\\" there again@@a page's name stands elsewhere too, or the list is gone"
 "the list comes before the fingerprint@@$F@@    blank; say \"In Weaver Web, open the page \\\"\$PAGE_FIRST\\\", at its first step, \\\"\$PAGE_STEP\\\".\"
    say \"Compare the fingerprint there with this, four rows of four groups, and tick its box:\"
    blank; grouped \"\$fp\"
    blank; say \"Then, under \\\"\$PAGE_WAITING\\\", pick this machine, \$BOX.\"@@    blank; say \"In Weaver Web, open the page \\\"\$PAGE_FIRST\\\", at its first step, \\\"\$PAGE_STEP\\\".\"
    say \"Then, under \\\"\$PAGE_WAITING\\\", pick this machine, \$BOX.\"
    say \"Compare the fingerprint there with this, four rows of four groups, and tick its box:\"
    blank; grouped \"\$fp\"@@W7: the code screen's order"
 "the fingerprint's box is not ticked@@$F@@, four rows of four groups, and tick its box:\"@@, four rows of four groups:\"@@the clean pass runs from start to end"
 "a count from the reader is not checked@@$F@@            [[ \${line#hidden } =~ ^[0-9]{1,9}\$ ]] \\@@            true \\@@a count that is not digits is refused before arithmetic"
 "ldd is found on nobody's PATH@@walk/read-lines.py@@        listed = libraries(ldd, real, folder if kind == \"stack\" else None)@@        listed = libraries(\"ldd\", real, folder if kind == \"stack\" else None)@@the ldd on nobody's PATH ran"
 "ldd runs though ldd differs@@walk/read-lines.py@@    if ldd_real in as_made and bash_real in as_made and record_real in as_made:@@    if bash_real in as_made and record_real in as_made:@@ldd ran though ldd differs"
 "ldd runs though bash differs@@walk/read-lines.py@@    if ldd_real in as_made and bash_real in as_made and record_real in as_made:@@    if ldd_real in as_made and record_real in as_made:@@ldd ran though bash differs"
 "a dropped survey's file is left@@$F@@    rm -f -- \"\${SURVEY_FILE%/*}\"/.survey.json.??????
@@@@a dropped survey's file stands beside the survey file"
 "/etc/weaver is not checked@@$F@@    folder \"\$R/etc/weaver\" root 755
@@@@/etc/weaver with the wrong mode stops the start"
 "NaN is read as a number@@walk/read-lines.py@@    \"\"\"NaN, Infinity and -Infinity are no JSON numbers, so a text holding one is refused.\"\"\"
    raise Bad()@@    \"\"\"NaN, Infinity and -Infinity are no JSON numbers, so a text holding one is refused.\"\"\"
    return float(name)@@a report holding NaN is refused"
 "an error of the reader is a traceback@@walk/read-lines.py@@    except Exception as e:  # any error is a fault, never a traceback on the console@@    except (Bad, OSError, UnicodeDecodeError, subprocess.SubprocessError) as e:@@the reader printed a traceback, or no fault line, in survey.log"
 "the report reader's errors reach the console@@$F@@| checked report \"\$SURVEY_FILE\" 2>>\"\$LOGS/survey.log\")@@| checked report \"\$SURVEY_FILE\")@@the reader's errors never reach the console"
 "a MANIFEST with no marker is said as lacking@@walk/read-lines.py@@    raise Damaged()  # no marker: the MANIFEST was not written whole@@    return None  # no marker: the MANIFEST was not written whole@@a MANIFEST with no links' marker is damaged"
 "a bad row of the MANIFEST is passed over@@walk/read-lines.py@@        if not m:
            raise Damaged()@@        if not m:
            continue@@a MANIFEST with a row outside its form is damaged"
 "a path named twice passes@@walk/read-lines.py@@        if name in rows:
            raise Damaged()
@@@@a MANIFEST with a path named in two rows is damaged"
 "a damaged MANIFEST is said as lacking@@$F@@    badmanifest)
@@    badmanifest_not)
@@a MANIFEST with no links' marker is damaged"
 "setup_closed sends to a setup's pairing page@@$F@@            setup_closed) refuse \"Weaver Web did not take this pairing.\" \"The page \\\"\$PAGE_FIRST\\\" in Weaver Web says why. Then type \$START.\" ;;@@            setup_closed) refuse \"The setup in Weaver Web is past its pairing step.\" \"Open the pairing page of a setup in Weaver Web again, then type \$START.\" ;;@@setup_closed sends the operator to the page Make an agent"
 "the last branch sends to a setup's pairing page@@$F@@            *) refuse \"Weaver Web refused the pairing.\" \"The page \\\"\$PAGE_FIRST\\\" in Weaver Web says why. Then type \$START.\" ;;@@            *) refuse \"Weaver Web refused the pairing.\" \"Check the setup's pairing page in Weaver Web, then type \$START.\" ;;@@a word the walk does not know, code_misses among them, takes the last branch"
 "a program that differs is listed by ldd@@walk/read-lines.py@@                say(\"differs\", name)
                continue@@                say(\"differs\", name)@@ldd ran on a program that differs"
 "the agent's programs are given no folder@@walk/read-lines.py@@        listed = libraries(ldd, real, folder if kind == \"stack\" else None)@@        listed = libraries(ldd, real, None)@@the agent's programs find their libraries through the folder the stack's record names"
 "every program is given the folder@@walk/read-lines.py@@        listed = libraries(ldd, real, folder if kind == \"stack\" else None)@@        listed = libraries(ldd, real, folder)@@the agent's programs find their libraries through the folder the stack's record names"
 "ldd is given the caller's environment@@walk/read-lines.py@@    env = {\"LC_ALL\": \"C\"}@@    env = dict(os.environ, LC_ALL=\"C\")@@the agent's programs find their libraries through the folder the stack's record names"
 "ldd runs where the record differs@@walk/read-lines.py@@    if ldd_real in as_made and bash_real in as_made and record_real in as_made:@@    if ldd_real in as_made and bash_real in as_made:@@ldd ran though the record of the libraries' folder differs"
 "an absent record is read as no folder@@$F@@2>/dev/null); then what=\"is missing\"@@2>/dev/null); then return 0@@a record of the libraries' folder that is missing is refused"
 "an empty record is read as no folder@@$F@@    elif [ -z \"\$lp\" ]; then what=\"is empty\"@@    elif [ -z \"\$lp\" ]; then return 0@@a record of the libraries' folder that is empty is refused"
 "a relative record is taken@@$F@@    elif ! [[ \$lp =~ ^/[A-Za-z0-9._+@/-]{1,4095}\$ ]] || [ \"\$(wc -l <\"\$LIBRARY_PATH\")\" -gt 1 ]; then@@    elif [ \"\$(wc -l <\"\$LIBRARY_PATH\")\" -gt 1 ]; then@@a record of the libraries' folder that is relative is refused"
 "a record of two lines is taken@@$F@@    elif ! [[ \$lp =~ ^/[A-Za-z0-9._+@/-]{1,4095}\$ ]] || [ \"\$(wc -l <\"\$LIBRARY_PATH\")\" -gt 1 ]; then@@    elif ! [[ \$lp =~ ^/[A-Za-z0-9._+@/-]{1,4095}\$ ]]; then@@a record of the libraries' folder that is two is refused"
 "the record is not compared@@$F@@ \"\$SURVEY\" \"\$CARDS_FILE\" \"\$LIBRARY_PATH\")@@ \"\$SURVEY\" \"\$CARDS_FILE\")@@a record of the libraries' folder that differs is refused"
 "the tmpfiles line makes the folder open to all@@walk/weaver-address-issue-tmpfiles.conf@@d /run/issue.d 0755 root root -@@d /run/issue.d 0777 root root -@@Issue: the tmpfiles line"
 "a confirmed address is given no plane@@$F@@    ask_plane \"\$c\"
}@@    :
}@@W2: two cards on two networks, each confirmed: the planes on separate cards and networks"
 "an address not confirmed is kept@@$F@@            no) assign_card \"\$c\" || return 0; break ;;@@            no) break ;;@@W2: an address not confirmed goes through the loop"
 "unused at the confirmation gives a plane@@$F@@            unused) left_unused \"\$c\"; return ;;@@            unused) left_unused \"\$c\"; break ;;@@W2: a card left unused says so, and a card past both planes is left as it is"
 "a word at the confirmation is taken for yes@@$F@@            *) again \"That is not yes, no or unused.\" \"Type yes, no or unused.\" ;;@@            *) break ;;@@W2: a word at the confirmation other than yes, no or unused is asked again"
 "a card with no address is given none@@$F@@        say \"\$c has no address.\"
        assign_card \"\$c\" || return 0@@        say \"\$c has no address.\"
        return 0@@W2: two cards with no address, each typed: written, shown, and given a plane"
 "a card that is down is asked about@@$F@@    if [ \"\$(card_state \"\$c\")\" != up ]; then
        say \"\$c is down@@    if false; then
        say \"\$c is down@@W2: a card that is down serves neither plane, and is left as it is"
 "a card past both planes is asked about@@$F@@    if [ -n \"\$P_MAN\" ] && [ -n \"\$P_DATA\" ]; then say \"Both planes have their card@@    if false; then say \"Both planes have their card@@W2: a card left unused says so, and a card past both planes is left as it is"
 "dhcp is not offered@@$F@@        dhcp) how=dhcp ;;
@@@@W2: a card given an address by DHCP holds the network's address"
 "unused at the loop is not offered@@$F@@        unused) left_unused \"\$c\"; return 1 ;;
@@@@W2: unused at the loop leaves a card with no address as it is"
 "an address of any kind is taken@@$F@@if bad or not host: sys.exit(1)@@if False: sys.exit(1)@@W2: each wrong answer of the step is said and asked again"
 "an address with no prefix is taken@@$F@@if \"/\" not in v: sys.exit(1)@@if False: sys.exit(1)@@W2: each wrong answer of the step is said and asked again"
 "a gateway off the network is taken@@$F@@                gateway_ok \"\$REPLY\" \"\$a\" && { gw=\$REPLY; break; }@@                { gw=\$REPLY; break; }@@W2: each wrong answer of the step is said and asked again"
 "name servers of another kind are taken@@$F@@                servers_ok \"\$REPLY\" \"\$a\" && { dns=\$REPLY; break; }@@                { dns=\$REPLY; break; }@@W2: each wrong answer of the step is said and asked again"
 "the setting is written without yes@@$F@@        if [ \"\$REPLY\" = no ]; then say \"Nothing was written for \$c.\"; continue; fi
@@@@W2: each wrong answer of the step is said and asked again"
 "Enter at the write question is taken for no@@$F@@            '') again \"Enter alone answers nothing here, so nothing is written yet.\" \"Type yes to write it, or no to choose again.\" ;;@@            '') REPLY=no; break ;;@@W2: Enter at the write question"
 "an answer keeps a space after it@@$F@@        while [[ \$REPLY == *[\$' \\t\\r'] ]]; do REPLY=\${REPLY%?}; done@@        :@@W2: an address with a space after it is taken as the address"
 "an answer keeps a space before it@@$F@@        while [[ \$REPLY == [\$' \\t\\r']* ]]; do REPLY=\${REPLY:1}; done@@        :@@W2: a gateway with a space before it is taken as the gateway"
 "a stray character is not named@@$F@@        [ -n \"\$what\" ] || return 0@@        return 0@@W2: an answer holding another character outside printable ASCII is named and asked again"
 "an answer is printed back as typed@@$F@@        [ -t 0 ] || printf '%s\\n' \"\$(visible \"\$REPLY\")\"@@        [ -t 0 ] || printf '%s\\n' \"\$REPLY\"@@a transcript holds a control character"
 "the console's level is not lowered@@$F@@quiet_kernel
check_readers@@check_readers@@the console's kernel messages are quieted at the console while the walk runs"
 "the console's level is not set back@@$F@@walk_end() { end_children; restore_kernel; }@@walk_end() { end_children; }@@the console's level after the walk"
 "the console's level is lowered over SSH@@$F@@    case \$TERMINAL in /dev/pts/*) return 0 ;; esac
@@@@the console's level over SSH"
 "a prefix at Weaver Web's address is not named@@$F@@        if [[ \$e == */* ]]; then@@        if false; then@@W7: Weaver Web's address with a prefix is refused by name"
 "the question does not say no prefix@@$F@@        say \"Type its address on the management network, with no prefix such as /24,\"@@        say \"Type its address on the management network,\"@@W7: the question for Weaver Web's address says that no prefix is wanted"
 "the question's prompt is the long line@@$F@@        ask \"Weaver Web's address:\"@@        ask \"Type its address on the management network, or its address and port as Weaver Web shows them:\"@@W7: lines of the question past 80 columns"
 "a setting NetworkManager refuses is taken@@$F@@        if [ \"\$r\" = 1 ]; then@@        if false; then@@W2: a setting NetworkManager refuses is said, and the loop offered again"
 "a card that got no address is taken@@$F@@        if [ \"\$r\" = 0 ] && wait_address \"\$c\" \"\$how\" \"\$a\"; then@@        if [ \"\$r\" = 0 ] && { wait_address \"\$c\" \"\$how\" \"\$a\" || true; }; then@@W2: a connection up with no address is waited for, then said"
 "the wait looks once@@$F@@NET_LOOKS=5@@NET_LOOKS=1@@the wait for an address"
 "the connection is not brought up@@$F@@    timeout \$((NET_WAIT + 10)) nmcli --wait \"\$NET_WAIT\" connection up id \"\$name\" >/dev/null 2>>\"\$LOGS/network.log\"@@    :@@W2: two cards with no address, each typed: written, shown, and given a plane"
 "an older connection of the name is kept@@$F@@    if [ -n \"\$had\" ] && ! nm delete id \"\$old\"; then@@    if false; then@@the first attempt's connection"
 "DHCP leaves IPv6 to NetworkManager@@$F@@        args+=(ipv4.method auto ipv6.method disabled)@@        args+=(ipv4.method auto)@@the DHCP connection"
 "the gateway is not written@@$F@@        [ -z \"\$gw\" ] || args+=(\"ipv\$fam.gateway\" \"\$gw\")@@        :@@the typed connections"
 "the name servers are not written@@$F@@        [ -z \"\$dns\" ] || args+=(\"ipv\$fam.dns\" \"\${dns// /,}\")@@        :@@the typed connections"
 "the other family is left on@@$F@@\"ipv\$other.method\" disabled)@@)@@the typed connections"
 "the record of cards is not written@@$F@@            rec_set \"\$STATE/cards\" \"\$c\" \"\$how\"@@            :@@the record after two typed cards"
 "a second run does not say what it wrote@@$F@@        typed) say \"Setup gave \$c its address before, as typed then.\" ;;@@        typed) ;;@@W2: a second run shows what the first run wrote and asks to confirm it"
 "the plane's Enter is not the plane before@@$F@@        r=\${REPLY:-\$def}@@        r=\$REPLY@@W2: a second run shows what the first run wrote and asks to confirm it"
 "the plane left is asked@@$F@@    if [ -n \"\$P_MAN\" ]; then P_DATA=\$c; say \"The management plane is on \$P_MAN, so \$c serves the data plane.\"; return; fi
@@@@W2: two cards with no address, each typed: written, shown, and given a plane"
 "both needs no word@@$F@@            [ \"\$REPLY\" = shared ] && { P_MAN=\$c P_DATA=\$c;@@            true && { P_MAN=\$c P_DATA=\$c;@@W2: Enter at the word asks the plane again, and no card for the data plane is refused"
 "a plane not named is taken@@$F@@        *) again \"That is not management, data or both.\" \"Type management, data or both.\" ;;@@        *) P_MAN=\$c; return ;;@@W2: each wrong answer of the step is said and asked again"
 "no management card passes@@$F@@        [ -n \"\$P_MAN\" ] || refuse \"No card serves the management plane@@        true || refuse \"No card serves the management plane@@W2: no card for the management plane is refused"
 "no data card passes@@$F@@        [ -n \"\$P_DATA\" ] || refuse \"No card serves the data plane@@        true || refuse \"No card serves the data plane@@W2: Enter at the word asks the plane again, and no card for the data plane is refused"
 "two cards on one network go on without the word@@$F@@        elif apart \"\${A_ADDR[\$m]}\" \"\${A_ADDR[\$d]}\"; then say \"The two planes are on separate@@        elif true; then say \"The two planes are on separate@@W2: two cards on one network go on only on the word, and the shared network is said"
 "Enter at one network's word goes on@@$F@@            [ \"\$REPLY\" = shared ] && { say \"The two planes share one network, as you chose.\"; layout=shared; }@@            { say \"The two planes share one network, as you chose.\"; layout=shared; }@@two cards on one network"
 "no network card passes@@$F@@        [ \"\${#N_NAME[@]}\" -gt 0 ] || refuse \"This machine has no network card.\"@@        true || refuse \"This machine has no network card.\"@@W2: a machine with no network card is refused"
 "a plane's address is not read again before the survey@@$F@@    planes_hold && return 0
    refuse@@    return 0
    refuse@@W6: a plane's address gone from its card before the survey is refused"
 "the address lines name SSH@@walk/address-issue@@print(\"Log in at this console as weaver, then type sudo weaver-setup.\")@@print(\"Log in at this console or over SSH as weaver, then type sudo weaver-setup.\")@@Issue: each card that is up shows its addresses of global scope, and the way to set up"
 "the address lines send a machine with no address to nmtui@@walk/address-issue@@print(\"Log in here as weaver, then type sudo weaver-setup, which sets the cards\\x27 addresses.\")@@print(\"Log in here as weaver and set one with nmtui, then type sudo weaver-setup.\")@@Issue: with no address of global scope on a card that is up, it says weaver-setup sets one"
 "the check lets one write through@@$F@@    check_readers
    if [ -f \"\$STATE/paired\" ]; then@@    check_readers; mkdir -p -- \"\$STATE\"; : >\"\$STATE/lock\"
    if [ -f \"\$STATE/paired\" ]; then@@--check changed the root"
 "the check keeps its scratch folder@@$F@@    rm -rf -- \"\$LOGS\"
@@@@--check left its scratch folder"
 "the check removes nothing on its end@@$F@@    trap check_end EXIT
@@@@--check left its scratch folder"
 "the check goes on into setup@@$F@@[ -z \"\$CHECK\" ] || check_only
@@@@--check: every reading before the first change is made and printed, and it ends where setup would go on"
 "the check runs as any account@@$F@@    [ \"\$(id -u)\" = 0 ] || refuse \"The check runs as root, as setup does.\"@@    true || refuse \"The check runs as root, as setup does.\"@@--check: it runs as root, as setup does"
 "a word setup does not know runs setup@@$F@@*) say \"Use: weaver-setup, or weaver-setup --check to read this machine as setup does and change nothing.\"; exit 2 ;;@@*) ;;@@--check: a word setup does not know is refused with its use, exit 2"
 "the check reads no files@@$F@@    check_files
    blank; read_net; show_net@@    blank; read_net; show_net@@--check: a refusal is printed as setup prints it, with its exit status, and the readings' logs shown"
 "a library link that leaves the folder is compared where it lands@@walk/read-lines.py@@                if os.path.abspath(f).startswith(base + \"/\") and not os.path.realpath(f).startswith(inside):@@                if os.path.abspath(f).startswith(base + \"/\") and False:@@W3: a link in the stack's folder to a file outside it is refused, by its name"
 "the seal is judged by the stamp alone@@$F@@    if [ ! -e \"\$STAMP\" ] && [ ! -L \"\$STAMP\" ] && [ ! -e \"\$MANIFEST\" ] && [ ! -L \"\$MANIFEST\" ]; then@@    if [ ! -e \"\$STAMP\" ] && [ ! -L \"\$STAMP\" ]; then@@--check: a MANIFEST with no stamp is a damaged seal, refused as setup refuses it"
 "the seal is judged by the MANIFEST alone@@$F@@    if [ ! -e \"\$STAMP\" ] && [ ! -L \"\$STAMP\" ] && [ ! -e \"\$MANIFEST\" ] && [ ! -L \"\$MANIFEST\" ]; then@@    if [ ! -e \"\$MANIFEST\" ] && [ ! -L \"\$MANIFEST\" ]; then@@--check: a stamp with no MANIFEST is a damaged seal, refused as setup refuses it"
 "setup itself reads a build target@@$F@@    if [ -n \"\$UNSEALED\" ]; then
        out=@@    if [ -n \"\$UNSEALED\" ] || [ ! -e \"\$MANIFEST\" ]; then
        out=@@setup itself on a build target is refused as a machine with no MANIFEST, as before"
 "the build target is not said@@$F@@        say \"This machine is not sealed: it holds neither the appliance's stamp nor its MANIFEST.\"
@@@@--check: a build target is read with its files compared with nothing, and every other reading made"
 "a build target's libraries are not listed@@walk/read-lines.py@@    if any(r == ldd_real for r, _, _ in programs) and@@    if False and any(r == ldd_real for r, _, _ in programs) and@@--check: on a build target a library missing through the record's folder is refused, in setup's words"
 "a build target's agent programs are not given the folder@@walk/read-lines.py@@list_libraries(root, ldd, root + folder_of(record_real), programs@@list_libraries(root, ldd, \"/nonexistent\", programs@@--check: a build target is read with its files compared with nothing, and every other reading made"
 "a file missing on a build target passes@@walk/read-lines.py@@            say(\"unreadable\", name)
            continue
        checked += 1
        programs.append@@            continue
        checked += 1
        programs.append@@--check: on a build target a file setup needs that is missing is refused, in setup's words"
 "the link's instance is not enabled@@$F@@    timeout 30 systemctl enable --quiet -- \"\$1\" 2>>\"\$LOGS/link.log\" \\@@    true \\@@W7: the link's calls"
 "the link's instance is started, not started again@@$F@@timeout 30 systemctl restart -- \"\$unit\"@@timeout 30 systemctl start -- \"\$unit\"@@W7: a walk started again after no admission does the step again"
 "the link's instance is named escaped@@$F@@link_unit() { printf '%s' \"\${LINK_TEMPLATE/@/@\$1}\"; }@@link_unit() { systemd-escape --template=\"\$LINK_TEMPLATE\" -- \"\$1\"; }@@W7: an agent name with a - names its instance as written"
 "the admission is read in every run of the unit@@$F@@-n 200 \"_SYSTEMD_INVOCATION_ID=\$id\"@@-n 200 -u \"\$unit\"@@W7: an admission in an earlier run of the service is not read as this one's"
 "the journal is read without -a@@$F@@journalctl -a -o cat --no-pager -n 200@@journalctl -o cat --no-pager -n 200@@the clean pass runs from start to end"
 "the admission is looked for once@@$F@@        [ \"\$(uptime_now)\" -ge \"\$end\" ] || sleep 1@@        break@@W7: an admission that comes later in the bound is waited for"
 "the bound is 10 seconds@@$F@@LINK_WAIT=30@@LINK_WAIT=10@@the bound: "
 "the run standing is read once@@$F@@        id=\$(run_of \"\$end\" \"\$unit\")@@        [ -n \"\${id:-}\" ] || id=\$(run_of \"\$end\" \"\$unit\")@@the waits: "
 "the link is said up unread@@$F@@            if [[ \$out == *\"\$agent (admin): admitted by \"* ]] &&@@            if true &&@@W7: no admission within the bound is a refusal that says where its reason is"
 "a look's bound runs past the wait@@$F@@    timeout \$((left < 10 ? left : 10)) \"\$@\"@@    timeout 10 \"\$@\"@@slow looks: "
 "the run is not read again after its lines@@$F@@ && [ \"\$(run_of \"\$end\" \"\$unit\")\" = \"\$id\" ]; then@@; then@@an admission of a run no longer standing is not taken"
 "link.log keeps nothing@@$F@@      timeout 10 journalctl -a -o cat --no-pager -n 40 -u \"\$unit\" 2>&1; } >>\"\$LOGS/link.log\"@@      :; } >/dev/null@@link.log: "
 "no admission goes on to paired@@$F@@    refuse \"Weaver Web did not admit the management link within \$LINK_WAIT seconds.\"@@    say \"Weaver Web did not admit the management link within \$LINK_WAIT seconds.\"@@a link never admitted was recorded as paired"
 "no admission says nowhere@@$F@@\"Its reason is in /var/lib/weaver-setup/link.log, and in the journal: journalctl -u '\$unit'. Type \$START to try again.\"@@\"Type \$START to try again.\"@@W7: no admission within the bound is a refusal that says where its reason is"
 "a running link is not looked at@@$F@@        link_line \"\$agent\" \"\$unit\"@@        :@@W9: a running link's last line is shown as it was recorded, with its time"
 "a link that is down goes on@@$F@@    refuse \"Setup goes no further while the link is down.\"@@    say \"Setup goes no further while the link is down.\"@@W9: a running service whose link is down is said, and the run stops: lost"
 "admitted anywhere in the line is an admission@@$F@@    if [[ \${line#*\"\$agent (admin): \"} == \"admitted by \"* ]]; then@@    if [[ \$line == *\"admitted by \"* ]]; then@@W9: a running service whose link is down is said, and the run stops: words"
 "a journal that fails holds no line@@$F@@ && [ ! -s \"\$err\" ] && [ -z \"\$line\" ]@@ && [ -z \"\$line\" ]@@W9: a journal that cannot be read is not said to hold no line"
 "the link's line is printed raw@@$F@@<<<\"\$line\" | LC_ALL=C tr -c '\\n -~' '?')@@<<<\"\$line\")@@W9: the line's other bytes do not reach the console"
 "a second run leaves the link alone@@$F@@    [ -z \"\$agent\" ] || { link_again \"\$agent\"; model_step; }@@    [ -z \"\$agent\" ] || model_step@@W9: a paired machine's second run enables and starts the link's service"
 "a second run starts a link that runs@@$F@@    if timeout 10 systemctl is-active --quiet -- \"\$unit\"; then@@    if false; then@@a running link's service was started again"
 "a second run enables a link that is enabled@@$F@@    if [ \"\$st\" != enabled ]; then@@    if :; then@@a running link's service was started again"
 "the start does not need admin-con's unit@@$F@@    { [ -f \"\$LINK_UNIT_FILE\" ] && [ ! -L \"\$LINK_UNIT_FILE\" ]; } || missing+=(\"admin-con's unit, \${LINK_UNIT_FILE#\"\$R\"}\")@@    :@@W1: an appliance file without admin-con's unit does not start"
 "the service is not asked for after the pairing@@$F@@    lay_config admin-con admin \"\$agent\"
    admin_service
@@    lay_config admin-con admin \"\$agent\"
@@the service's start and the link's"
 "a service not running is not started@@$F@@        if ! timeout 10 systemctl is-active --quiet -- \"\$u\"; then@@        if false; then@@W7: a unit of the weaver-admin service not enabled is enabled, one not running is started"
 "a unit not enabled is not enabled@@$F@@        if [ \"\$(timeout 10 systemctl is-enabled -- \"\$u\" 2>/dev/null)\" != enabled ]; then@@        if false; then@@W7: a unit of the weaver-admin service not enabled is enabled, one not running is started"
 "a service that does not start goes on@@$F@@|| refuse \"The weaver-admin service's unit, \$u, did not start.\"@@|| say \"The weaver-admin service's unit, \$u, did not start.\"@@W7: a weaver-admin service that does not start is refused"
 "the start does not need the service's units@@$F@@|| missing+=(\"the weaver-admin service's unit, \${UNIT_DIR#\"\$R\"}/\$p\")@@|| :@@W1: an appliance file without the weaver-admin service's unit does not start"
 "the start does not need the service's account@@$F@@    for a in weaver-gatecon weaver-admincon weaver-admin weaver-pair nobody; do@@    for a in weaver-gatecon weaver-admincon weaver-pair nobody; do@@W1: an appliance file without the weaver-admin account does not start"
 "a config with its key inline is laid@@$F@@(\"key\", \"local_address\", \"admin_socket\", \"models_dir\"))@@(\"local_address\", \"admin_socket\", \"models_dir\"))@@W7: a config adopt wrote with a key of its own is not laid"
 "the config is laid readable by all@@$F@@chown root:weaver-admincon -- \"\$tmp\" && chmod 0640 -- \"\$tmp\"@@chown root:weaver-admincon -- \"\$tmp\" && chmod 0644 -- \"\$tmp\"@@W7: the config's laying"
 "the request names no group@@$F@@request --key-file \"\$key\" --group \"\$group\"@@request --key-file \"\$key\"@@W7: the key's account"
 "the key is copied, not renamed@@$F@@    mv -T --no-copy -- \"\$from\" \"\$to\" ||@@    cp -- \"\$from\" \"\$to\" ||@@W7: the key's move"
 "the adopt runs as admin-con's account@@$F@@as weaver-pair \"\$WEB_BIN/\$con\" adopt@@as weaver-admincon \"\$WEB_BIN/\$con\" adopt@@W7: the commands' accounts"
 "a service that exits at start reads running@@$F@@    if [ \"\$states\" != \$'active\\nactive' ]; then@@    if false; then@@W7: a weaver-admin service that starts and does not stay running is refused"
 "a link stop is put back before the model@@$F@@    heading \"The model\"
@@    heading \"The model\"
    timeout 30 systemctl stop -- \"\$(link_unit \"\$(rec_get \"\$STATE/paired\" agent)\")\" 2>/dev/null || :
@@the model step's calls"
 "a pull is put back in the model step@@$F@@    heading \"The model\"
@@    heading \"The model\"
    as weaver-admincon \"\$WEB_BIN/admin-con\" setup pull --config /dev/null --into \"\$R\$models\" >/dev/null 2>&1 </dev/null || :
@@the model step's calls"
 "the model step comes before the link@@$F@@do_after_pairing
model_step
make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"
finish@@model_step
do_after_pairing
make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"
finish@@the model step's place"
 "a second run says nothing of the model@@$F@@    [ -z \"\$agent\" ] || { link_again \"\$agent\"; model_step; }@@    [ -z \"\$agent\" ] || link_again \"\$agent\"@@W9: a paired machine's second run says the model moves at Confirm"
 "a walk resumed after the pairing says nothing of the model@@$F@@    do_after_pairing; model_step; make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"; finish@@    do_after_pairing; make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"; finish@@W7: a machine paired before goes on after the pairing"
 "the model step asks for Enter@@$F@@    say \"In Weaver Web, pick the agent's model and press \\\"\$PAGE_MODEL\\\". Pick its cards and press \\\"\$PAGE_PLACE\\\". Then press \\\"\$PAGE_BUILD\\\".\"
@@    say \"In Weaver Web, pick the agent's model and press \\\"\$PAGE_MODEL\\\". Pick its cards and press \\\"\$PAGE_PLACE\\\". Then press \\\"\$PAGE_BUILD\\\".\"
    ask \"Then press Enter here:\"
@@and asks for no Enter"
 "the button pressed again is not said@@$F@@    say \"If Weaver Web says the move failed or ended, press \\\"\$PAGE_BUILD\\\" there again, and it resumes.\"
@@@@the model step's place"
 "the models disk is not handed over at its mount@@$F@@chown weaver-admincon:weaver-admincon -- \"\$R\$p\" && chmod 0755 -- \"\$R\$p\"@@true@@W5: the models disk's hand-over"
 "the models disk is handed over closed@@$F@@chown weaver-admincon:weaver-admincon -- \"\$R\$p\" && chmod 0755 -- \"\$R\$p\"@@chown weaver-admincon:weaver-admincon -- \"\$R\$p\" && chmod 0700 -- \"\$R\$p\"@@the place step's hand-over"
 "the models disk is handed to root@@$F@@chown weaver-admincon:weaver-admincon -- \"\$R\$p\" && chmod 0755 -- \"\$R\$p\"@@chown root:root -- \"\$R\$p\" && chmod 0755 -- \"\$R\$p\"@@the place step's hand-over"
 "the state disk is handed over too@@$F@@    if [ \"\$role\" = models ]; then
        # Its label@@    if :; then
        # Its label@@W5: the models disk's hand-over"
 "models_dir is not written@@$F@@facts = {\"local_address\": address, \"admin_socket\": socket, \"models_dir\": models}@@facts = {\"local_address\": address, \"admin_socket\": socket}@@W7: models_dir in admin-con's config"
 "models_dir names the default whatever the record@@$F@@\"\$m\" \"\$ADMIN_SOCKET\" \"\$models\"; rc=\$?@@\"\$m\" \"\$ADMIN_SOCKET\" /mnt/weaver/models; rc=\$?@@the typed place"
 "models_dir is written unquoted@@$F@@% (k, v) for k, v in facts.items())@@% (k, v) for k, v in facts.items()).replace(chr(34), \"\")@@today's admin-con on models_dir"
 "a config with a models_dir of its own is laid@@$F@@\"admin_socket\", \"models_dir\")):
    sys.exit(1)
facts = {\"local_address\": address, \"admin_socket\": socket, \"models_dir\": models}@@\"admin_socket\")):
    sys.exit(1)
facts = {\"local_address\": address, \"admin_socket\": socket}
if \"models_dir\" not in doc: facts[\"models_dir\"] = models@@W7: a config adopt wrote with a models_dir of its own is not laid"
 "a config is laid with no models place on record@@$F@@[[ \$models =~ ^/[A-Za-z0-9._/-]+\$ ]] || refuse@@[[ \$models =~ ^/[A-Za-z0-9._/-]+\$ ]] || :@@W7: a config is not laid with no models disk's place on record"
 "the last capability row is skipped@@$F@@while IFS= read -r line || [ -n \"\$line\" ]; do@@while IFS= read -r line; do@@W1: a malformed last line with no newline"
 "a connection that does not come up is taken@@$F@@connection up id \"\$name\" >/dev/null 2>>\"\$LOGS/network.log\" || return 2@@connection up id \"\$name\" >/dev/null 2>>\"\$LOGS/network.log\"@@W2: a connection that does not come up"
 "read-net reads UNKNOWN as up@@walk/read-net.py@@up = link.get(\"operstate\") == \"UP\"@@up = link.get(\"operstate\") in (\"UP\", \"UNKNOWN\")@@W2: an UNKNOWN card"
 "the look replays the journal@@$F@@mount -o ro,norecovery --@@mount -o ro --@@W4: the look's mount"
 "the disk number is read as octal@@$F@@n=\$((10#\$REPLY))@@n=\$((REPLY))@@W4: a number with a leading zero is read as decimal"
 "the models disk is offered for the state@@$F@@    if [ \"\$role\" = state ] && [ \"\$(rec_get \"\$STATE/disk-models\" shape)\" != folder ]; then@@    if false; then@@W4: the models disk is refused as the state disk"
 "the paired record is not checked@@$F@@\"since=\$(date -u +%Y-%m-%d)\" || rec_fail@@\"since=\$(date -u +%Y-%m-%d)\"@@W7: a record of the pairing that cannot be written"
 "the stack folder is not normalized@@walk/read-lines.py@@base = os.path.normpath(folder)@@base = folder@@W3: a link to a file outside the stack's folder is refused where the record ends in a slash"
 "an unknown member is a difference though the same@@walk/read-lines.py@@if any((k in old) != (k in new) or differ(old.get(k), new.get(k)) for k in (set(old) | set(new)) - known):@@if (set(old) | set(new)) - known:@@W9: a member no version knows, the same on both sides"
 "the values are compared by Python's ==@@walk/read-lines.py@@        if type(a) is not type(b):
            return True@@        return a != b@@W9: a member no version knows, 1 in the file and true now"
 "a refused delete at the start keeps the earlier connection aside@@$F@@nm delete id \"\$new\" || stuck=1; fi@@nm delete id \"\$new\" || return 1; fi@@W2: net-new-kept-first: the walk names the connection left"
 "a refused delete in the rollback keeps the earlier connection aside@@$F@@        nm delete id \"\$new\" || stuck=1
        [ -z@@        nm delete id \"\$new\" || { unfinished \"\$c\"; return 3; }
        [ -z@@W2: net-new-kept-rename: the walk names the connection left"
 "an earlier connection that cannot take its name back is said as put back@@$F@@then nm modify id \"\$old\" connection.id \"\$name\" || stuck=1@@then nm modify id \"\$old\" connection.id \"\$name\" || return 1@@W2: an earlier connection that cannot take its name back is named as left"
 "a fraction is read as a float@@walk/read-lines.py@@,
                         parse_float=decimal.Decimal)@@)@@W9: two fractions that differ past a float's precision are a difference"
 "the disk is not read again before the erase@@$F@@[ \"\${D_SERIAL[\$j]}\" != \"\$serial\" ]@@false@@W4: a disk not as it was shown is not erased"
 "a disk whose partitions changed is erased@@$F@@ || [ \"\${D_DETAIL[\$j]}\" != \"\$detail\" ]@@@@W4: a disk whose partitions changed since it was shown is not erased"
 "a stopped hand-over is chosen again@@$F@@    if { [ -n \"\$f\" ] || [ -n \"\$u\" ]; } && [ -n \"\$p\" ] && fstab_has \"\$role\" \"\$p\" && mounted_here \"\$role\" \"\$p\"; then@@    if false; then@@W5: the next run finishes the hand-over"
 "a models place is handed over with no label@@$F@@            chown root:root -- \"\$R\$p\" \\@@            true \\@@W5: the next run labels the recorded place too"
 "the models disk is not labelled@@$F@@            restorecon -R -- \"\$R\$p\" 2>>\"\$LOGS/places.log\" \\@@            true \\@@W5: a models disk that takes no label"
 "the models disk is labelled with SELinux off@@$F@@        if [ -e \"\$R/sys/fs/selinux/enforce\" ]; then@@        if true; then@@W5: a label with SELinux off"
 "a models place not handed over is taken as done@@$F@@        && { [ \"\$role\" != models ] || handed_over \"\$p\"; }@@        && true@@W5: a models place recorded and bound but not handed over"
 "the models place's owner is not read@@$F@@    [ \"\$(stat -c %U -- \"\$at\" 2>/dev/null)\" = weaver-admincon ] && @@    @@W5: a models place recorded and bound but not handed over"
 "the models place's mode is not read@@$F@@ && [ \"\$(stat -c %a -- \"\$at\" 2>/dev/null)\" = 755 ]@@@@W5: a models place handed over closed is handed over again"
 "a folder's hand-over is read at its place@@$F@@        at=\$R\$f@@        :@@W4: a walk resumed after the folders finds them set up"
 "the exchange's config is read through a link@@$F@@    f = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK@@    f = os.open(name, os.O_RDONLY | os.O_NONBLOCK@@W7: a config in the exchange that is a link is not laid"
 "a second name of a file elsewhere is read@@$F@@if s.st_nlink != 1:@@if False:@@W7: a config in the exchange that is a hardlink is not laid"
 "a FIFO in the exchange is read@@$F@@if not stat.S_ISREG(s.st_mode):@@if False:@@W7: a config in the exchange that is a fifo is not laid"
 "a disk whose UUID another shares is kept@@$F@@            if [ \"\${D_TWINS[\$i]}\" != - ]; then@@            if false; then@@W4: a kept disk whose UUID another disk shares is refused, naming both"
 "the earlier connection goes before the new one is added@@$F@@    nm add \"\${args[@]}\" || return 1@@    nm delete id \"\$name\"; nm add \"\${args[@]}\" || return 1@@a refused setting took the earlier connection away"
 "unused says nothing changed after a write@@$F@@    *\" \$1 \"*) say \"\$1 is left unused. Setup gives it no plane. It keeps@@    *\" never \"*) say \"\$1 is left unused. Setup gives it no plane. It keeps@@and unused says the card keeps the connection written for it"
 "stop at the disk question is not read@@$F@@        if [ \"\$REPLY\" = stop ]; then@@        if false; then@@W4: stop at the disk question ends the walk where no disk fits"
 "a command without privilege reads the console@@$F@@as() { as_fed \"\$@\" </dev/null; }@@as() { as_fed \"\$@\"; }@@W7: a command without privilege kept the terminal or read it"
 "a command without privilege shares root's session@@$F@@exec setsid --wait setpriv --reuid=@@exec setpriv --reuid=@@W7: a command without privilege kept the terminal or read it"
 "a second run's transcripts show the day of the run@@tests/test-walk.sh@@ \"\$S/w/sr/root/var/lib/weaver-setup/made\"
@@
@@transcripts show the day of the run"
 "the transcripts' comparison reads every pair as the same@@tests/test-walk.sh@@same_transcripts() { diff -r -- \"\$1\" \"\$2\" >\"\$3\" 2>&1; }@@same_transcripts() { : >\"\$3\"; }@@the transcripts' comparison reads a changed transcript as the same"
 "the anchor check refuses no row@@tests/perturb-walk.sh@@        print(\"STALE@@        bad -= 1; print(\"FINE@@perturb-walk.sh: a row standing twice"

 "a connection is named after --@@$F@@connection up id \"\$name\" >/dev/null@@connection up -- \"\$name\" >/dev/null@@W2: two cards with no address, each typed"
 "the new connection stays when the earlier one will not step aside@@$F@@        nm delete id \"\$new\" || { unfinished \"\$c\"; return 3; }@@:@@net-aside-refused: the card's connections are now"
 "the new connection stays when it cannot take the name@@$F@@        nm delete id \"\$new\" || stuck=1
        [ -z@@        [ -z@@net-rename-refused-first: the card's connections are now"
 "the earlier connection keeps its aside name@@$F@@        [ -z \"\$had\" ] || nm modify id \"\$old\" connection.id \"\$name\" || stuck=1@@        :@@net-rename-refused-replace: the card's connections are now"
 "a refused delete of the earlier connection is not put back@@$F@@nm modify id \"\$name\" connection.id \"\$new\" && nm modify id \"\$old\" connection.id \"\$name\" && nm delete id \"\$new\"@@true@@net-delete-refused-replace: the card's connections are now"
 "a refusal not put back is said as put back@@$F@@        if [ \"\$r\" = 3 ]; then@@        if false; then@@W2: a refusal NetworkManager will not let setup put back is said as it is"
 "unused says a card not put back is as it was@@$F@@    *\" \$1 \"*) say \"\$1 is left unused. Setup gives it no plane. Its connections@@    *\" never \"*) say \"\$1 is left unused. Setup gives it no plane. Its connections@@W2: a refusal NetworkManager will not let setup put back is said as it is"
 "an earlier connection a stopped walk left aside is deleted@@$F@@then nm modify id \"\$old\" connection.id \"\$name\" || stuck=1@@then nm delete id \"\$old\" || stuck=1@@the connection left aside"
 "a command without privilege holds the walk's lock@@$F@@    } <&0 9>&- &@@    } <&0 &@@W7: commands without privilege hold the walk's lock"
 "the walk's end leaves the sessions it started@@$F@@walk_end() { end_children; restore_kernel; }@@walk_end() { restore_kernel; }@@W7: the call waiting for the code outlived the walk"
 "the walk's end signals sessions alone@@$F@@        if kill -TERM -- \"-\$p\" 2>/dev/null || { ours \"\$p\" && kill -TERM -- \"\$p\" 2>/dev/null; }; then@@        if kill -TERM -- \"-\$p\" 2>/dev/null; then@@W7: end_children and a command outside its own session"
 "the walk's end signals a pid whose start time moved@@$F@@    ours() { local t; t=\$(head -n 1 -- \"\$CHILDREN/\$1\" 2>/dev/null) && [ -n \"\$t\" ] && [ \"\$(started \"\$1\")\" = \"\$t\" ]; }@@    ours() { true; }@@W7: end_children and a command outside its own session"
 "a command runs before its record stands@@$F@@until [ -s \"\$CHILDREN/\$BASHPID\" ]; do@@until true; do@@W7: as_fed with no record: rc=1 ran"
 "a child runs on once its walk is gone@@$F@@kill -0 \"\$w\" 2>/dev/null || exit 1@@kill -0 \"\$w\" 2>/dev/null || break@@W7: a walk killed before the record: the command ran"
 "a record that cannot be written is no failure@@$F@@        say \"The record of a command the walk started could not be written in \$CHILDREN, so the command was not run.\"
        return 1@@        say \"The record of a command the walk started could not be written in \$CHILDREN, so the command was not run.\"
        return 0@@W7: as_fed with no record: rc=0 not run"
 "the walk lives on past an interrupt@@$F@@    trap walk_end EXIT@@    trap walk_end EXIT; trap '' INT@@W7: the walk outlived Ctrl-C at the pairing code"
 "a session is not recorded@@$F@@        exec setsid --wait setpriv@@        rm -f -- \"\$CHILDREN/\$BASHPID\"; exec setsid --wait setpriv@@the walk typed again left the call an earlier walk left"
 "a twin below a disk is not seen@@walk/read-disks.py@@    everything = list(every(data.get(\"blockdevices\") or []))@@    everything = [d for d in data.get(\"blockdevices\") or [] if d.get(\"type\") == \"disk\"]@@W4: a kept disk whose UUID a partition elsewhere shares is refused"
 "a refusal of a number offers no stop@@$F@@\"Type one of the numbers shown, or type stop.\"@@\"Type one of the numbers shown.\"@@W4: refused-bad-number does not offer stop"
 "a refusal of a typed name offers no stop@@$F@@name, so nothing was changed.\" \"Choose the disk again, or type stop.\"@@name, so nothing was changed.\" \"Choose the disk again.\"@@W4: refused-wrong-name does not offer stop"
 "a disk not as it was shown offers no stop@@$F@@as it was shown, so nothing was changed.\" \"Choose the disk again, or type stop.\"@@as it was shown, so nothing was changed.\" \"Choose the disk again.\"@@W4: refused-disk-swapped does not offer stop"
 "a pid recorded in another boot is signalled@@$F@@[ \"\$b\" = \"\$now\" ] && @@true && @@W7: the walk typed after a reboot signalled"
 "the record of a session carries no boot@@$F@@\"\$(started \"\$p\")\" \"\$(boot_id)\"@@\"\$(started \"\$p\")\" \"\"@@the walk typed again left the call an earlier walk left"
 "a session a killed walk left is not ended@@$F@@    end_children
    for p in@@    for p in@@the walk typed again left the call an earlier walk left"
 "the next walk signals the group alone@@$F@@    end_children
    for p in@@    for p in \"\${left[@]}\"; do kill -KILL -- \"-\$p\" 2>/dev/null; rm -f -- \"\$CHILDREN/\$p\"; done
    for p in@@W7: a record of a command not yet in its own session"
 "an earlier walk's record goes while its process stands@@$F@@    end_children
    for p in@@    end_children; rm -f -- \"\$CHILDREN\"/*
    for p in@@W7: the record of a process that stands"
 "a config past 64 KiB is read@@$F@@if len(b) > 65536:@@if False:@@W7: a config in the exchange past 64 KiB is not laid"
 "a name is read by its spelling, not its parsed name@@$F@@any(k in doc for k in (\"key\", \"local_address\", \"admin_socket\", \"models_dir\"))@@any(l.split(\"=\")[0].strip() in (\"key\", \"local_address\", \"admin_socket\", \"models_dir\") for l in text.splitlines())@@W7: a config adopt wrote with a quoted key of its own is not laid"
 "the box facts are written after the document@@$F@@        f.write(head + text)@@        f.write(text + head)@@the box facts of a config ending in a table"
 "the system's own disk is erased like any@@$F@@            put_folder \"\$role\" system && return 0; continue@@            lay_disk \"\$role\" \"\$words\" \"\$i\" && return 0; continue@@W4: the system's own disk is offered as a folder"
 "the state disk is formatted again for the models@@$F@@            put_folder \"\$role\" state && return 0; continue@@            lay_disk \"\$role\" \"\$words\" \"\$i\" && return 0; continue@@W4: the state disk picked for the models holds them in a folder"
 "back records the folder@@$F@@    [ \"\$REPLY\" = folder ] || return 1@@    true@@the folder recorded on back"
 "a folder's free space is not read@@$F@@            small_state \"This system's own disk has\" \"\$(gib \"\$free\") free\" || return 1@@            :@@W4: state in a folder under 10 GiB free is a warning"
 "back after the warning goes on@@$F@@    [ \"\$REPLY\" = \"go on\" ]@@    true@@W4: back after the warning does not choose again"
 "the bind loses nofail@@$F@@none bind,nofail 0 0\"@@none bind 0 0\"@@W4: the folder's fstab line"
 "a folder is not bound@@$F@@        mount --bind -- \"\$R\$f\" \"\$R\$p\" >/dev/null 2>&1 && mounted_here@@        true && mounted_here@@W4: with one spare disk, one use goes in a folder"
 "a bind is not told from another mount@@$F@@            && [ \"\$(stat -L -c %d:%i -- \"\$R\$f\" 2>/dev/null)\" = \"\$(stat -L -c %d:%i -- \"\$R\$2\" 2>/dev/null)\" ]@@            && true@@W4: a place where the folder is not bound is not taken as set up"
 "the folder is not left open to read@@$F@@make_path \"\$f\" && chown root:root -- \"\$R\$f\" && chmod 0755 -- \"\$R\$f\"@@make_path \"\$f\" && chown root:root -- \"\$R\$f\" && chmod 0700 -- \"\$R\$f\"@@W4: the state folder's mode"
 "a folder's place may be the folder@@$F@@            case \$p/ in \"\$f\"/*) why=\"it is the \$role folder, or inside it\" ;; esac@@            :@@W4: a folder's place is never the folder"
 "the other use's folder may be a place@@$F@@        if [ -z \"\$why\" ] && [ \"\$(rec_get \"\$STATE/disk-\$other_role\" on)\" = system ]; then@@        if false; then@@W4: a place is never the other use's folder"
 "a folder's state disk is not checked@@$F@@            && [ \"\$(rec_get \"\$STATE/disk-\$1\" host)\" = \"\$(rec_get \"\$STATE/disk-state\" uuid)\" ]@@            && true@@W4: a folder on a disk that is no longer the state disk is chosen again"
 "the state disk in use is refused for the models@@$F@@        # The state disk before the in-use refusal: on a resumed walk it is mounted at its place.@@        [ \"\${D_STATUS[\$i]}\" != inuse ] || { again \"Part of that disk is \${D_DETAIL[\$i]}.\" \"Choose another disk.\"; continue; }@@W4: the state disk, mounted at its place, still takes the models"
 "state on the system disk is not said to fill it@@$F@@        say \"What state holds can fill this system's own disk, which the machine runs from.\"@@        :@@W4: with no spare disk, both uses go in folders"
 "a folder's path that is a link is taken@@$F@@            why=\$(folder_problem \"\$role\" \"\$f\")@@            why=@@W4: a folder's path that is a link is refused"
 "only the folder's own name is checked@@$F@@    done < <(tr '/' '\\n' <<<\"\${1#/}\")@@    done < <(tr '/' '_' <<<\"\${1#/}\")@@W5: a place an account owns is refused"
 "an unread free space passes@@$F@@        if ! [[ \$free =~ ^[0-9]+\$ ]]; then@@        if false; then@@W4: a system disk's free space that cannot be read is said"
 "the state disk is told by its old name@@$F@@        if [ -n \"\$other\" ] && [ \"\${D_UUID[\$i]}\" = \"\$other\" ]; then@@        if [ -n \"\$other\" ] && { [ \"\${D_UUID[\$i]}\" = \"\$other\" ] || [ \"\${D_NAME[\$i]}\" = sdb ]; }; then@@W4: a disk that took the state disk's recorded name is laid as any"
 "the models disk is told by its old name@@$F@@        if [ -n \"\$mine\" ] && [ \"\${D_UUID[\$i]}\" = \"\$mine\" ]; then@@        if [ -n \"\$mine\" ] && { [ \"\${D_UUID[\$i]}\" = \"\$mine\" ] || [ \"\${D_NAME[\$i]}\" = sdb ]; }; then@@W4: a disk that took the models disk's recorded name is laid as any"
 "a disk in use counts for the default@@$F@@        if [ \"\${D_STATUS[\$i]}\" != inuse ] ||@@        if true ||@@W4: a disk in use for something else is not counted"
 "a use's own disk is not counted for the default@@$F@@ && [[ \" \${own[*]} \" == *\" \${D_UUID[\$i]} \"* ]]; }; then@@ && false; }; then@@and the disks for the default are said"
 "a disk chosen before is named as recorded@@$F@@        i=\$(index_of_uuid \"\$(rec_get \"\$STATE/disk-\$role\" uuid)\") && name=\${D_NAME[\$i]}@@        :@@and the state disk is named as it stands now"
 "a part open to every account is taken@@$F@@        if (( 8#\$m & 8#022 )); then echo@@        if false; then echo@@W4: a folder under a part any account may write in is refused"
 "a mode that cannot be read passes@@$F@@|| { echo \"the mode of \$part cannot be read\"; return; }@@|| m=0@@W4: a part whose mode cannot be read is refused"
 "a part is made under the umask@@$F@@mkdir -m 0755 -- \"\$R\$part\" || return 1@@mkdir -- \"\$R\$part\" || return 1@@W4: the parts the walk made under umask 0077"
 "the caller's umask is kept@@$F@@umask \"\$(printf '%04o' \$(( 8#\$(umask) | 8#022 )))\"@@:@@W4: the walk's record under umask 0000"
 "a handed-over models folder is refused@@$F@@    [ \"\$o\" = root ] || { [ \"\$role\" = models ] && [ \"\$o\" = weaver-admincon ]; } ||@@    [ \"\$o\" = root ] ||@@W4: the models folder, handed over before, is bound again"
 "any use's folder may be the link's account's@@$F@@{ [ \"\$role\" = models ] && [ \"\$o\" = weaver-admincon ]; }@@{ [ \"\$o\" = weaver-admincon ]; }@@W4: a state folder an account owns is refused"
 "a folder that is a link is taken@@$F@@    if [ -L \"\$R\$f\" ]; then echo \"\$f is a link\"; return; fi@@    :@@W4: a folder's path that is a link is refused"
 "a folder open to every account is taken@@$F@@    if (( 8#\$m & 8#022 )); then echo \"accounts other than root can write in \$f\"; fi@@    :@@W4: a folder open to every account's writing is refused"
 "a first walk makes no agent@@$F@@model_step
make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"
finish@@model_step
finish@@the clean pass runs from start to end"
 "a walk resumed after the pairing makes no agent@@$F@@    do_after_pairing; model_step; make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"; finish@@    do_after_pairing; model_step; finish@@W7: a walk resumed after the pairing makes the agent"
 "the agent's step comes before the pairing's end@@$F@@do_after_pairing
model_step
make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"
finish@@make_agent \"\$(rec_get \"\$STATE/answered\" agent)\"
do_after_pairing
model_step
finish@@a walk that stopped before the machine was paired asked about the agent"
 "the agent's step comes before the model's@@$F@@do_after_pairing
model_step
make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"
finish@@do_after_pairing
make_agent \"\$(rec_get \"\$STATE/paired\" agent)\"
model_step
finish@@the steps' order"
 "a second run under stop makes no agent@@$F@@        [ -z \"\$agent\" ] || make_agent \"\$agent\"
        say \"Setup runs once@@        say \"Setup runs once@@The agent: Confirm standing, the agent is made"
 "a second run under ask makes no agent@@$F@@        [ -z \"\$agent\" ] || make_agent \"\$agent\"
        say \"Nothing else changes@@        say \"Nothing else changes@@The agent: under ask, the agent is made after the checks"
 "under ask the agent's step comes before the checks@@$F@@        say \"Setup checks the network and the card again, and compares this machine with its survey file. It leaves the disks as they are.\"
@@        [ -z \"\$agent\" ] || make_agent \"\$agent\"
        say \"Setup checks the network and the card again, and compares this machine with its survey file. It leaves the disks as they are.\"
@@The agent: under ask, the step's place"
 "a later run does the agent's step again@@$F@@    if [ -f \"\$STATE/made\" ]; then
        if [ \"\$(rec_get \"\$STATE/made\" outcome)\" = stopped ]@@    if false; then
        if [ \"\$(rec_get \"\$STATE/made\" outcome)\" = stopped ]@@The agent: once the agent is set up, a later run says so"
 "a later run hides that create-agent.sh stopped@@$F@@        if [ \"\$(rec_get \"\$STATE/made\" outcome)\" = stopped ]; then@@        if false; then@@The agent: a later run says that create-agent.sh stopped before its last steps"
 "Confirm is not waited for@@$F@@        confirmed | unusable) return 0 ;;@@        confirmed | unusable | none) return 0 ;;@@The agent: before Confirm the walk says so and asks again"
 "the wait is said at every ask@@$F@@            [ \"\$said\" = none ] || say \"The agent's model is not in place yet@@            say \"The agent's model is not in place yet@@The agent: the asks while waiting"
 "a wait whose input ends is not a stop@@$F@@say \"Type \$START to wait again.\"; exit 1@@say \"Type \$START to wait again.\"; exit 0@@The agent: a wait whose input ends stops"
 "an ask Weaver Web does not answer stops the walk@@$F@@            said=unreachable ;;@@            said=unreachable; exit 1 ;;@@The agent: an ask Weaver Web does not answer is asked again"
 "a store that cannot be read stops the walk@@$F@@            store_unavailable)
@@            store-not)
@@The agent: a store that cannot be read is asked again"
 "a store that cannot be read is asked without end@@$F@@                [ \"\$store\" -lt \"\$STORE_ASKS\" ] || refuse@@                true || refuse@@The agent: a store that is never read stops the walk"
 "another answer keeps the count@@$F@@ && store=\$((store + 1)) || store=0@@ && store=\$((store + 1))@@The agent: a store that cannot be read is asked again"
 "a busy answer stops the walk@@$F@@            busy)
@@            busy-not)
@@The agent: a busy answer is waited on"
 "a refused ask is asked again@@$F@@            *) refuse \"Weaver Web would not say how to set up the agent: it refused the question (\${CONFIRMED[1]:-other}).\" \"Its reason is in /var/lib/weaver-setup/describe.log. Type \$START to try again.\" ;;@@            *) : ;;@@The agent: a refused ask stops the walk, naming the reason"
 "an answer setup cannot read is asked again@@$F@@        *) refuse \"Setup cannot read what Weaver Web said about the agent.\" \"Its reason is in /var/lib/weaver-setup/describe.log. Type \$START to try again.\" ;;@@        *) : ;;@@The agent: an answer outside the grammar stops the walk"
 "an answer for another agent is taken in the walk@@$F@@        other) refuse \"Weaver Web answered for another agent, not \$agent.\"@@        other-not) refuse \"Weaver Web answered for another agent, not \$agent.\"@@The agent: an answer for another agent stops the walk"
 "an answer for another agent is taken by the reader@@walk/read-lines.py@@        if obj.get(\"agent\") != agent:
            emit(\"other\")@@        if False:
            emit(\"other\")@@The agent: an answer for another agent stops the walk"
 "setup describe is asked as root@@$F@@            as weaver-admincon \"\$WEB_BIN/admin-con\" setup describe --config@@            \"\$WEB_BIN/admin-con\" setup describe --config@@The agent: the describe ask"
 "choices named twice are read@@walk/read-lines.py@@        if k in out:
            raise Bad()@@        if False:
            raise Bad()@@The agent: an answer outside the grammar stops the walk"
 "unusable choices are not looked for@@$F@@        [ \"\${CONFIRMED[0]}\" = confirmed ] || unusable \"\${CONFIRMED[2]:-}\"
@@@@The agent: confirmed choices with no file type stop the walk"
 "unusable choices reach create-agent.sh@@walk/read-lines.py@@            if type(d) is not int or not 0 <= d <= U32_MOST:@@            if type(d) is not int:@@The agent: unusable choices reached create-agent.sh"
 "a missing file type is not named@@$F@@    file_type) refuse \"The confirmed choices name no file type@@    file_type-not) refuse \"The confirmed choices name no file type@@The agent: confirmed choices with no file type stop the walk"
 "a path setup does not pass is not named@@$F@@    artifact) refuse \"The confirmed model's path@@    artifact-not) refuse \"The confirmed model's path@@The agent: a model's path that climbs out of its snapshot stops the walk"
 "a file type outside create-agent.sh's is taken@@walk/read-lines.py@@        if lay.get(\"file_type\") not in FILE_TYPES:
            raise Unusable()@@        if False:
            raise Unusable()@@The agent: confirmed choices with no file type stop the walk"
 "a path that climbs is taken@@walk/read-lines.py@@    if any(c in (\".\", \"..\") for c in value.split(\"/\")):@@    if False:@@The agent: a model's path that climbs out of its snapshot stops the walk"
 "a negative device is taken@@walk/read-lines.py@@            if type(d) is not int or not 0 <= d <= U32_MOST:@@            if type(d) is not int:@@The agent: a value create-agent.sh does not take stops the walk"
 "a whole scale has no point@@walk/read-lines.py@@    return text if \".\" in text else text + \".0\"@@    return text@@The agent: the adapter's options"
 "agent-directory is not written@@$F@@        && mv -T -- \"\$tmp\" \"\$STACK_DIR/\$1\"; } 2>/dev/null@@        && rm -f -- \"\$tmp\"; } 2>/dev/null@@The agent: agent-directory:"
 "agent-directory is closed to its readers@@$F@@&& chown root:root -- \"\$tmp\" && chmod 0644 -- \"\$tmp\" \\@@&& chown root:root -- \"\$tmp\" && chmod 0600 -- \"\$tmp\" \\@@The agent: agent-directory:"
 "agent-directory is not given to root@@$F@@&& chown root:root -- \"\$tmp\" && chmod 0644 -- \"\$tmp\" \\@@&& chmod 0644 -- \"\$tmp\" \\@@The agent: agent-directory:"
 "agent-directory moves under a standing agent@@$F@@    if agent_stands; then@@    if false; then@@The agent: where another agent stands, setup does not move where agents go"
 "the agent's folder is not said@@$F@@    if [ \"\$now\" = \"\$place\" ]; then say \"The agent's folder goes on the state disk, at \$place.\"; return 0; fi@@    if [ \"\$now\" = \"\$place\" ]; then return 0; fi@@The agent: after a refusal, a rerun asks Weaver Web again and makes the agent"
 "root's walk leaves out --root-operator@@$F@@\"\$ca\" \"\$@\" --root-operator >\"\$out\"@@\"\$ca\" \"\$@\" >\"\$out\"@@create-agent.sh's call:"
 "root's settings reach create-agent.sh@@$F@@{ ( unset WEAVER_ADMIN_CONFIG WEAVER_STACK_RECORD; exec \"\$ca\"@@{ ( exec \"\$ca\"@@The agent: create-agent.sh's settings"
 "sudo's walk runs create-agent.sh as root@@$F@@{ as_person \"\$SUDO_USER\" \"\$ca\" \"\$@\" >\"\$out\"@@{ \"\$ca\" \"\$@\" >\"\$out\"@@create-agent.sh through sudo:"
 "sudo's walk passes --root-operator@@$F@@{ as_person \"\$SUDO_USER\" \"\$ca\" \"\$@\" >\"\$out\"@@{ as_person \"\$SUDO_USER\" \"\$ca\" \"\$@\" --root-operator >\"\$out\"@@create-agent.sh through sudo:"
 "the person is not told who runs create-agent.sh@@$F@@        say \"create-agent.sh runs as \$SUDO_USER, and asks for that account's password through sudo where sudo needs it.\"
@@@@The agent: through sudo, create-agent.sh runs as the person, who is told so"
 "root's create-agent.sh reads the console@@$F@@--root-operator >\"\$out\" 2>\"\$err\" </dev/null ); }@@--root-operator >\"\$out\" 2>\"\$err\" ); }@@The agent: create-agent.sh's standard input"
 "the person's create-agent.sh reads the console@@$F@@\"\$ca\" \"\$@\" >\"\$out\" 2>\"\$err\" </dev/null; }@@\"\$ca\" \"\$@\" >\"\$out\" 2>\"\$err\"; }@@create-agent.sh's session and input"
 "create-agent.sh lets go of the walk's lock@@$F@@{ as_person \"\$SUDO_USER\" \"\$ca\" \"\$@\" >\"\$out\"@@{ as_person \"\$SUDO_USER\" \"\$ca\" \"\$@\" 9>&- >\"\$out\"@@W7: commands without privilege hold the walk's lock"
 "--no-schema is left out@@$F@@        args+=(--no-schema --connector-role operator --apply)@@        args+=(--connector-role operator --apply)@@The agent: create-agent.sh is not given --no-schema alone"
 "create-agent.sh is run as a plan@@$F@@        args+=(--no-schema --connector-role operator --apply)@@        args+=(--no-schema --connector-role operator)@@create-agent.sh's call:"
 "the models disk's place is left off the model@@$F@@--artifact \"\$models/\${CONFIRMED[2]}\"@@--artifact \"\${CONFIRMED[2]}\"@@create-agent.sh's call:"
 "the adapter is left out@@$F@@        [ \"\${CONFIRMED[8]}\" = - ] || args+=(@@        true || args+=(@@The agent: the adapter's options"
 "create-agent.log is not kept@@$F@@cat -- \"\$out\"; printf -- '--- its standard error\\n'; cat -- \"\$err\"; } >>\"\$LOGS/create-agent.log\"@@cat -- \"\$out\"; printf -- '--- its standard error\\n'; cat -- \"\$err\"; } >/dev/null@@The agent: create-agent.log"
 "the shell's notice of a death reaches the console@@$F@@--root-operator >\"\$out\" 2>\"\$err\" </dev/null ); } 2>>\"\$LOGS/create-agent.log\"@@--root-operator >\"\$out\" 2>\"\$err\" </dev/null ); }@@The agent: the signal's record"
 "the record making is written after create-agent.sh@@$F@@        rec_put \"\$STATE/making\" \"tools=\$TOOLS\" \"confirmed=\$confirmed\" || rec_fail
        say \"Setup runs create-agent.sh@@        say \"Setup runs create-agent.sh@@The agent: create-agent.sh ran with no record"
 "the record making is not there while create-agent.sh runs@@$F@@        rec_put \"\$STATE/making\" \"tools=\$TOOLS\" \"confirmed=\$confirmed\" || rec_fail
        say \"Setup runs create-agent.sh@@        : >\"\$STATE/making.not\" || rec_fail
        say \"Setup runs create-agent.sh@@The agent: the record before create-agent.sh"
 "create-agent.sh runs over a config root that stood@@$F@@        if [ -e \"\$root\" ] || [ -L \"\$root\" ]; then@@        if false; then@@The agent: a config root that stood is not run over"
 "a run that stopped while create-agent.sh ran is not said@@$F@@            [ -z \"\$(rec_get \"\$STATE/making\" confirmed)\" ] || { blank; say \"An earlier run@@            true || { blank; say \"An earlier run@@The agent: a run that stopped while create-agent.sh ran is said"
 "an earlier run is blamed where setup left no record@@$F@@            [ -z \"\$(rec_get \"\$STATE/making\" confirmed)\" ] || { blank; say \"An earlier run@@            false || { blank; say \"An earlier run@@and no earlier run is blamed where setup left no record"
 "the status judges whether the agent was made@@$F@@        if stands \"\$root\"; then
            if [ \"\$CREATED\" = 0 ]; then outcome=made@@        if [ \"\$CREATED\" = 0 ]; then
            if [ \"\$CREATED\" = 0 ]; then outcome=made@@The agent: create-agent.sh ending 0 with no config root is refused by the look"
 "an agent create-agent.sh left early is said set up@@$F@@            else outcome=stopped stream=\$STATE/create-agent.err@@            else outcome=made stream=\$STATE/create-agent.err@@The agent: an agent made before create-agent.sh failed stands"
 "a refusal leaves the record making@@$F@@            rec_put \"\$STATE/making\" \"tools=\$TOOLS\" || rec_fail
        fi
        blank; say \"create-agent.sh ended@@        fi
        blank; say \"create-agent.sh ended@@The agent: after a refusal"
 "create-agent.sh's last words are not shown@@$F@@say \"create-agent.sh ended with \$CREATED. Its last words:\"; shown \"\$stream\"@@say \"create-agent.sh ended with \$CREATED. Its last words:\"@@The agent: a refusal by create-agent.sh stops the walk, with its words"
 "every line create-agent.sh wrote is shown@@$F@@shown() { tail -n 12 -- \"\$1\" |@@shown() { cat -- \"\$1\" |@@The agent: the lines shown of a long output"
 "create-agent.sh's control bytes reach the console@@$F@@| LC_ALL=C tr -c '\\n -~' '?' | sed 's/^/  /'; }@@| sed 's/^/  /'; }@@The agent: a long output is shown in its last lines"
 "an agent create-agent.sh left early is not said so@@$F@@        [ \"\$outcome\" = made ] || say \"The agent \$agent stands, and create-agent.sh stopped before its last steps.@@        true || say \"The agent \$agent stands, and create-agent.sh stopped before its last steps.@@The agent: an agent made before create-agent.sh failed stands"
 "the end says set up after create-agent.sh stopped@@$F@@    if [ \"\$outcome\" = made ]; then say \"The agent \$agent is set up.\"@@    if true; then say \"The agent \$agent is set up.\"@@and is not said to be set up"
 "the link is started again once the agent stands@@$F@@    link_left \"\$agent\"
    show_validate@@    start_link \"\$agent\"
    link_left \"\$agent\"
    show_validate@@The agent: the step's order"
 "the weaver-admin service is not looked at once create-agent.sh has ended@@$F@@ has looked at it already, before this step.
        admin_service
@@ has looked at it already, before this step.
@@The agent: the weaver-admin service is looked at once create-agent.sh has ended"
 "a rerun is not told of the link and the grants@@$F@@    link_left \"\$agent\"
    show_validate@@    [ -z \"\${CREATED:-}\" ] || link_left \"\$agent\"
    show_validate@@The agent: a rerun after the agent was made goes on at validate"
 "a rerun asks Weaver Web again though the agent was made@@$F@@    case \$outcome in made | stopped) stands \"\$root\" || outcome= ;; *) outcome= ;; esac@@    outcome=@@The agent: a rerun after the agent was made goes on at validate"
 "a recorded outcome the disk denies is trusted@@$F@@    case \$outcome in made | stopped) stands \"\$root\" || outcome= ;; *) outcome= ;; esac@@    case \$outcome in made | stopped) ;; *) outcome= ;; esac@@The agent: a recorded outcome the disk denies is not trusted"
 "validate is not asked@@$F@@    show_validate \"\$agent\"
    today=@@    VALIDATED=loop
    today=@@The agent: the validate ask"
 "validate is asked on another base@@$F@@    ( unset WEAVER_ADMIN_CONFIG; exec timeout -k 5 60 \"\$R\${worker%/*}/weaver-admin\"@@    ( exec timeout -k 5 60 \"\$R\${worker%/*}/weaver-admin\"@@The agent: the validate ask"
 "weaver-admin reads the console@@$F@@weaver-admin\" validate \"\$1\" </dev/null@@weaver-admin\" validate \"\$1\"@@The agent: weaver-admin's standard input"
 "any refusal by validate is shown as a new agent's@@$F@@    refused/config_invalid/loop)@@    refused/*/*)@@The agent: a refusal a new agent does not owe stops the walk"
 "a refusal naming another field is shown as a new agent's@@$F@@    refused/config_invalid/loop)@@    refused/config_invalid/*)@@The agent: a refusal naming another field stops the walk"
 "no state schema is a refusal that stops@@$F@@    refused/config_invalid/state-schema)@@    refused/config_invalid/state-schema-not)@@The agent: an agent with a loop and no state schema is shown so"
 "validated is not an answer@@$F@@    validated//)@@    validated-not//)@@The agent: an agent that validates is shown so"
 "a refusal's field is not shown@@$F@@        [ \"\$field\" = - ] && field= || field=\", naming \$field\"@@        field=@@The agent: a refusal naming another field stops the walk"
 "a refusal that exits 0 is read@@walk/read-lines.py@@    elif status == 1:
        field = obj.get(\"field\")@@    elif status in (0, 1):
        field = obj.get(\"field\")@@The agent: an answer whose status denies it stops the walk"
 "weaver-admin's standard error reaches the console@@$F@@run_checked validate.log validate -- admin_validate \"\$agent\")@@run_checked files.log validate -- admin_validate \"\$agent\")@@The agent: validate.log"
 "the record made does not keep validate's answer@@$F@@        \"validate=\$VALIDATED\" \"since=\$today\" || rec_fail@@        \"since=\$today\" || rec_fail@@The agent: the records"
 "the record making is kept once the agent is made@@$F@@    rm -f -- \"\$STATE/making\"
    if [ \"\$outcome\" = made ]@@    if [ \"\$outcome\" = made ]@@The agent: the records"
 "the record made is written before validate answers@@$F@@    show_validate \"\$agent\"
    today=@@    rec_put \"\$STATE/made\" \"outcome=\$outcome\" || rec_fail
    show_validate \"\$agent\"
    today=@@made was recorded after an answer that stops the walk"
 "the list's prefix is not looked for@@$F@@    for k in worker-binary spu-binary gate-binary coordination-root prefix; do@@    for k in worker-binary spu-binary gate-binary coordination-root; do@@W1: a list with no prefix stops the start"
 "create-agent.sh is not looked for as a program@@$F@@&& [ -x \"\$R\$v/deploy/create-agent.sh\" ] || return 1@@&& [ -f \"\$R\$v/deploy/create-agent.sh\" ] || return 1@@W1: a create-agent.sh that cannot be run stops the start"
 "the files create-agent.sh sources are not looked for@@$F@@            for f in \$CREATE_FILES; do [ -f \"\$R\$v/deploy/\$f\" ] || return 1; done ;;@@            ;;@@W1: a deploy copy without a file create-agent.sh sources stops the start"
 "create-agent.sh is not compared with the appliance's record@@$F@@    for k in \$CREATE_FILES; do files+=(\"\$R\$p/deploy/\$k\"); done@@    for k in \${CREATE_FILES#* }; do files+=(\"\$R\$p/deploy/\$k\"); done@@W3: a create-agent.sh that differs from the MANIFEST is refused"
 "the files create-agent.sh sources are not compared@@$F@@    for k in \$CREATE_FILES; do files+=(\"\$R\$p/deploy/\$k\"); done@@    for k in create-agent.sh; do files+=(\"\$R\$p/deploy/\$k\"); done@@W3: a file create-agent.sh sources that differs is refused"
 "the end leaves out where the agent's folder is@@$F@@    say \"The agent's folder is under \$(head -n 1 -- \"\$STACK_DIR/agent-directory\" 2>/dev/null).\"
@@@@the clean pass runs from start to end"
 "the end leaves out what Weaver Web brings@@$F@@    blank; say \"The agent's state and its loop come from Weaver Web's pages. Setup brings neither, and loads nothing.\"
@@@@the clean pass runs from start to end"
 "the agent's folder is not said where it is written@@$F@@    say \"The agent's folder goes on the state disk, at \$place.\"
}@@}@@The agent: Confirm standing, the agent is made"
 "a place that cannot be recorded does not stop the walk@@$F@@refuse \"Setup cannot record where the agent's folder goes.\" \"Type \$START to try again.\"@@: \"Setup cannot record where the agent's folder goes.\" \"Type \$START to try again.\"@@The agent: a place for agents that cannot be recorded stops the walk"
 "a place that cannot be recorded leaves a file@@$F@@2>/dev/null || { rm -f -- \"\$tmp\"; return 1; }@@2>/dev/null || { return 1; }@@The agent: a place that cannot be recorded"
 "the state disk is formatted without project quotas@@$F@@    [ \"\$role\" != state ] || { features=(-O quota,project); quota=(quota=project); }@@    [ \"\$role\" != state ] || { quota=(quota=project); }@@the formatting calls"
 "the models disk is formatted with project quotas@@$F@@    [ \"\$role\" != state ] || { features=(-O quota,project); quota=(quota=project); }@@    features=(-O quota,project); [ \"\$role\" != state ] || quota=(quota=project)@@the formatting calls"
 "the state disk's line loses prjquota@@$F@@then echo defaults,nofail,prjquota@@then echo defaults,nofail@@fstab lines (nofail)"
 "the models disk's line gains prjquota@@$F@@    if [ \"\$1\" = state ] && [ \"\$(rec_get \"\$STATE/disk-state\" quota)\" = project ]; then echo defaults,nofail,prjquota@@    if [ \"\$(rec_get \"\$STATE/disk-state\" quota)\" = project ]; then echo defaults,nofail,prjquota@@fstab lines (nofail)"
 "the state disk is mounted without project quotas until the next start@@$F@@mount \${opts:+-o \"\$opts\"} -- \"UUID=\$u\" \"\$R\$p\"@@mount -- \"UUID=\$u\" \"\$R\$p\"@@the mount calls"
 "the survey does not see the state disk's project quotas@@$F@@mount \${opts:+-o \"\$opts\"} -- \"UUID=\$u\" \"\$R\$p\"@@mount -- \"UUID=\$u\" \"\$R\$p\"@@the survey's project_quota"
 "the state disk's record does not say it has project quotas@@$F@@    record_disk \"\$role\" \"\$i\" \"\$u\" \"\${quota[@]}\"@@    record_disk \"\$role\" \"\$i\" \"\$u\"@@the disks' records of project quotas"
 "a kept state disk is mounted with project quotas@@$F@@    if [ \"\$1\" = state ] && [ \"\$(rec_get \"\$STATE/disk-state\" quota)\" = project ]; then echo defaults,nofail,prjquota@@    if [ \"\$1\" = state ]; then echo defaults,nofail,prjquota@@W4: a kept state disk with an agent's folder is kept, not formatted"
 "a state disk an earlier setup formatted is given a new line@@$F@@    if [ \"\$1\" = state ] && [ \"\$(rec_get \"\$STATE/disk-state\" quota)\" = project ]; then echo defaults,nofail,prjquota@@    if [ \"\$1\" = state ] && [ -n \"\$(rec_get \"\$STATE/formatted\" \"\$(rec_get \"\$STATE/disk-state\" uuid)\")\" ]; then echo defaults,nofail,prjquota@@a machine an earlier setup made, its state disk without project quotas, is found set up"
 "state without project quotas is not told so@@$F@@    [ \"\$(rec_get \"\$STATE/disk-state\" quota)\" != project ] || return 0
    say \"State here@@    return 0
    say \"State here@@W4: a kept state disk is told once that it has no project quotas"
 "a state disk with project quotas is told it has none@@$F@@    [ \"\$(rec_get \"\$STATE/disk-state\" quota)\" != project ] || return 0
    say \"State here@@    say \"State here@@and the walk says nothing of project quotas where the state disk has them"
 "the disks set up now are not told of project quotas@@$F@@    state_quota_note
    if mi=@@    if mi=@@W4: state in a folder on the system's own disk is told once"
 "the disks set up before are not told of project quotas@@$F@@        state_quota_note
    else
        say \"Setup was started@@    else
        say \"Setup was started@@and says again, after that line, that state has no project quotas"
 "the walk does not go on after the line on project quotas@@$F@@    say \"Only a limit on an agent's home folder needs them. Setup goes on.\"
}@@    say \"Only a limit on an agent's home folder needs them. Setup goes on.\"; exit 1
}@@W4: a kept state disk with an agent's folder is kept, not formatted"
 "validate's bound does not end a program that ignores SIGTERM@@$F@@exec timeout -k 5 60 \"\$R\${worker%/*}/weaver-admin\"@@exec timeout 60 \"\$R\${worker%/*}/weaver-admin\"@@The agent: a validate past its bound"
 "create-agent.sh's files are not compared before it runs@@$F@@        # Before anything is written for the agent, the files this run is about to run.
        agent_files
@@        # Before anything is written for the agent, the files this run is about to run.
@@The agent: a differing file of create-agent.sh's"
 "the files create-agent.sh sources are left out of the step's comparison@@$F@@    for k in \$CREATE_FILES; do files+=(\"\$R\$prefix/deploy/\$k\"); done
@@    files+=(\"\$R\$prefix/deploy/create-agent.sh\")
@@The agent: a file of create-agent.sh's that differs stops a second run before create-agent.sh"
 "weaver-admin is not compared before validate is asked@@$F@@    local agent=\$1 kind what field
    agent_files
@@    local agent=\$1 kind what field
@@The agent: a weaver-admin that differs stops a run that goes on at validate"
 "a link that does not run is said to go on@@$F@@    if ! timeout 10 systemctl is-active --quiet -- \"\$unit\"; then
        say \"The management link's service, \$unit, is not running now@@    if false; then
        say \"The management link's service, \$unit, is not running now@@The agent: a link that does not run once the agent is made is said"
 "the agent's files are checked as root@@$F@@| checked \"\${reader[@]}\" 2>>@@| /usr/bin/python3 -I \"\$HERE/read-lines.py\" \"\${reader[@]}\" 2>>@@The agent: the readings of the files as nobody"
 "weaver-admin's libraries are listed at the agent's step alone@@$F@@    for p in weaver-admin weaver-state; do stack+=@@    for p in weaver-state; do stack+=@@W3: the agent's programs find their libraries through the folder the stack's record names"
 "a box command of the agent's step runs as root@@$F@@            as weaver-admincon \"\$WEB_BIN/admin-con\" setup describe@@            \"\$WEB_BIN/admin-con\" setup describe@@a box command ran as root"
 "weaver-admin is left out of the step's comparison@@$F@@\"\${files[@]}\" -- \"\$R\${worker%/*}/weaver-admin\" | checked \"\${reader[@]}\"@@\"\${files[@]}\" -- | checked \"\${reader[@]}\"@@The agent: a weaver-admin that differs stops a run that goes on at validate"
 "a paired name with capitals reaches create-agent.sh@@$F@@if ! [[ \$agent =~ ^[a-z][a-z0-9]{1,15}\$ ]] ||@@if ! [[ \$agent =~ ^[A-Za-z][A-Za-z0-9]{1,15}\$ ]] ||@@The agent: a paired name create-agent.sh does not take stops the walk before Weaver Web is asked"
 "a reserved word is taken for an agent's name@@$F@@ || [[ \$agent =~ ^(gatecon|admincon|pair|stack|admin.*)\$ ]]; then@@; then@@The agent: a paired name that is a reserved word stops the walk as well"
 "that Weaver Web finds the agent by itself is not said@@$F@@    say \"Weaver Web finds the agent by itself, in about a minute, and then checks its model.\"
@@@@The agent: Confirm standing, the agent is made"
 "what to press where a part failed is not said@@$F@@    say \"If its page says that a part failed, press the button there again.\"
@@@@The agent: Confirm standing, the agent is made"
 "the name is judged after the operator is told to press the button@@$F@@    # Before the operator is told to press the button that starts the model's move.
    agent_named \"\$(rec_get \"\$STATE/paired\" agent)\"
@@    # Before the operator is told to press the button that starts the model's move.
@@and the operator is not told to press the button that would start the model's move"
 "a damaged record of the files is taken for a fault to try again@@$F@@    nomanifest | badmanifest) refuse \"This appliance's record of its files, \${MANIFEST#\"\$R\"}, is missing or damaged, so setup cannot check the agent's programs.\" \\
        \"Make this machine again from the appliance file.\" ;;
@@@@The agent: a record of the files that is damaged stops the step"
 "the quotas are not in the format's record@@$F@@\"\$role\${quota:+ \$quota}\"@@\"\$role\"@@W4: the format's record:"
 "a kept disk's quotas are not taken up@@$F@@\"state quota=project\" ] || kept=(quota=project)@@\"state quota=project\" ] || kept=()@@W4: the quotas after a cut:"
 "quotas are taken from an earlier setup's record@@$F@@[ \"\$role\" != state ] || [ \"\$formatted_here\" != \"state quota=project\" ] || kept=@@[ \"\$role\" != state ] || [ -z \"\$formatted_here\" ] || kept=@@W4: quotas taken from an earlier setup's record"
 "quotas are taken up for the models@@$F@@[ \"\$role\" != state ] || [ \"\$formatted_here\" != \"state quota=project\" ] || kept=@@[ \"\$formatted_here\" != \"state quota=project\" ] || kept=@@W4: a disk kept for the models was recorded with quotas"
 "a models place is not judged at the question@@$F@@            if [ -z \"\$why\" ] && [ \"\$role\" = models ]; then@@            if false; then@@W5: a place create-agent.sh does not take for the models is refused at the question"
 "a models place is judged without the state disk's place@@$F@@    why=\$(models_refusal \"\$place\" \"\$2\")@@    why=\$(models_refusal \"\$place\" /nowhere)@@The agent: a models place inside a typed state place stops the walk"
 "a models place that cannot be judged is taken@@$F@@                    || refuse \"Setup cannot check a place for the models.\"@@                    || : \"Setup cannot check a place for the models.\"@@W5: a models place that cannot be judged stops the walk"
 "models-root is not written@@$F@@        point_models \"\$models\" \"\$place\"
@@@@The agent: models-root:"
 "models-root moves under a standing agent@@$F@@\"\$place\" ] && agent_stands; then@@\"\$place\" ] && false; then@@The agent: where another agent stands, setup does not move where models are read"
 "a standing agent with no models-root holds its own place up@@$F@@if [ \"\${now:-\$DEFAULT_MODELS_DIR}\" != \"\$place\" ]@@if [ \"\$now\" != \"\$place\" ]@@The agent: another agent whose models are at the same place holds nothing up"
 "a models-root that cannot be written is passed over@@$F@@stack_set models-root \"\$place\" || refuse@@stack_set models-root \"\$place\" || :@@The agent: a models place that cannot be recorded stops the walk"
 "an earlier setup's models place is not judged@@$F@@    [ -z \"\$why\" ] || refuse \"The models are at@@    [ -n \"\" ] && refuse \"The models are at@@The agent: a models place create-agent.sh does not take stops the walk before it runs"
 "a scale out of range is taken@@walk/read-lines.py@@    if not 0 <= value <= SCALE_MOST:@@    if False:@@the reader and create-agent.sh part on scale"
 "a scale past f32's largest is taken@@walk/read-lines.py@@    if not 0 <= value <= SCALE_MOST:@@    if not 0 <= value:@@the reader and create-agent.sh part on scale"
 "a repeated device is taken@@walk/read-lines.py@@        if len(set(devices)) != len(devices):@@        if False:@@the reader and create-agent.sh part on devices"
 "a capacity below the turn's bound is taken@@walk/read-lines.py@@CAPACITY_LEAST = 4096@@CAPACITY_LEAST = 1@@the reader and create-agent.sh part on context_capacity"
 "the chosen tools are not passed@@$F@@        [ \"\$TOOLS\" = none ] || args+=(--tools \"\$TOOLS\")
@@@@The agent's tools: both gave"
 "shell-con is not asked for beside its tools@@$F@@        [[ \$TOOLS != *run_python* ]] || args+=(--shell-con)
@@@@The agent's tools: both gave"
 "Enter alone settles the tools@@$F@@            yes) rec_put \"\$STATE/making\"@@            yes | \"\") rec_put \"\$STATE/making\"@@no answer stands before a yes"
 "the tools are not recorded at the yes@@$F@@            yes) rec_put \"\$STATE/making\" \"tools=\$TOOLS\" || rec_fail; return 0 ;;@@            yes) return 0 ;;@@The agent's tools: the record after the stop"
 "an answer that cannot be recorded is gone past@@$F@@            yes) rec_put \"\$STATE/making\" \"tools=\$TOOLS\" || rec_fail; return 0 ;;@@            yes) rec_put \"\$STATE/making\" \"tools=\$TOOLS\"; return 0 ;;@@  before anything more is done"
 "a refused making forgets the tools@@$F@@            rec_put \"\$STATE/making\" \"tools=\$TOOLS\" || rec_fail
        fi
@@            rm -f -- \"\$STATE/making\"
        fi
@@The agent's tools: after a refused making"
 "the tools are asked again where an agent may stand@@$F@@        if [ -n \"\$(rec_get \"\$STATE/making\" confirmed)\" ]; then@@        if false; then@@where an agent may stand, the recorded answer is said and nobody is asked"
 "the tools are not asked again where no agent was made@@$F@@        if [ -n \"\$(rec_get \"\$STATE/making\" confirmed)\" ]; then@@        if true; then@@where no agent was made, the next run shows the recorded answer and asks again"
 "a recorded answer turns into none where every part is gone@@$F@@        [ \"\$before\" = none ] || refuse@@        true || refuse@@an answer that no part is left for stops the run"
 "an old record counts as the shell@@$F@@            TOOLS=none; return 0
        fi@@            TOOLS=sh; return 0
        fi@@The agent's tools: an old record gave --tools sh"
 "a recorded tool's part is not looked for@@$F@@                [ -z \"\$why\" ] || refuse \"This machine lacks@@                true || refuse \"This machine lacks@@a fixed tool whose part is gone stops the run"
 "a recorded value setup never writes is taken@@$F@@    *) return 1 ;;
    esac
}
# agent_tools@@    *) echo \"\$1\" ;;
    esac
}
# agent_tools@@a recorded value setup never writes stops the run"
 "the shell is taken where its part is missing@@$F@@        shell) [ -n \"\$shell\" ] || TOOLS=sh ;;@@        shell) TOOLS=sh ;;@@The agent's tools: without /opt/weaver/bin/brush"
 "Python is taken where its part is missing@@$F@@        python) [ -n \"\$python\" ] || TOOLS=run_python,write_file ;;@@        python) TOOLS=run_python,write_file ;;@@The agent's tools: without /opt/weaver/bin/weaver-shell-con"
 "the shell's list of commands is not looked for@@$F@@ && tool_file shell-binary .applets@@@@without /opt/weaver/bin/brush.applets the machine's lack is named"
 "the manifest of shell-con's Python is not looked for@@$F@@tool_file python-interpreter && [ -f \"\$v\" ] && [ ! -L \"\$v\" ] ||@@tool_file python-interpreter ||@@without /opt/weaver/lib/weaver-shell-con-python.manifest the machine's lack is named"
 "a link stands for a tool's part@@$F@@[ -f \"\$R\$v\${2-}\" ] && [ ! -L \"\$R\$v\${2-}\" ]@@[ -f \"\$R\$v\${2-}\" ]@@a link in a part's place is no part"
 "the tools alone recorded read as a making@@$F@@            [ -z \"\$(rec_get \"\$STATE/making\" confirmed)\" ] ||@@            [ ! -f \"\$STATE/making\" ] ||@@  and create-agent.sh is not said to have run"
 "the record made does not name the tools@@$F@@\"tools=\${TOOLS:-none}\" \"confirmed=@@\"confirmed=@@The agent's tools: both gave"
 "a machine with no tool's part is asked@@$F@@    if [ -n \"\$shell\" ] && [ -n \"\$python\" ]; then
@@    if false; then
@@a machine with no part of any tool asks nothing"
 "an ldd row of no known shape is passed over@@walk/read-lines.py@@        elif line and not LDD_NO_FILE.fullmatch(line):@@        elif False:@@a program with a row of no shape ldd prints is refused"
 "a library path with a space is not read@@walk/read-lines.py@@LDD_FOUND = re.compile(r\"\\t(.+?) => (/.+) @@LDD_FOUND = re.compile(r\"\\t(\\S+) => (/\\S+) @@a library whose path holds a space is compared"
 "a lease moved at the shared word is recorded as it was@@$F@@        seen_hold && break@@        break@@an address changed while one network is asked about is asked again"
 "the record takes an address nobody confirmed@@$F@@\"data=\${SEEN[\$P_DATA]}\"@@\"data=\${A_ADDR[\$(plane_addr \"\$P_DATA\")]}\"@@an added address: "
 "the prompt does not read who runs the walk@@walk/setup-prompt.sh@@            WALK_RUNNER=root) cmd=\"weaver-setup\" ;;@@            WALK_RUNNER=root) cmd=\"sudo weaver-setup\" ;;@@W0: WALK_RUNNER=root names"
 "the prompt names a command it could not read@@walk/setup-prompt.sh@@    local cmd= line@@    local cmd=weaver-setup line@@W0: no settings file"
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
if ! mkdir -p -- "$ROOT/runs" || ! D=$(mktemp -d "$ROOT/runs/perturb-rows-XXXXXX") || [ -z "$D" ]; then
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
    cp -rp "$ROOT"/{walk,tests} "$C/"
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
    timeout "$cap" bash "$C/tests/test-walk.sh" >"$C.out" 2>&1; rc=$?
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
        echo "MISSED   $name (exit $rc; its output kept in $C.out)"; grep -E '^(FAIL|==)' <<<"$out" | sed 's/^/         /'
    fi
    rm -rf -- "$C"
    echo "$is" >"$D/$i.is"
}

# start I: row I's copy, made here so the driver knows it from the first, and its job, the
# leader of a process group of its own, so a terminal's interrupt reaches the driver alone.
start() {
    local i=$1
    # A row whose scratch folder cannot be made does not run, so nothing is copied or
    # changed outside it.
    if ! cop[i]=$(mktemp -d "$ROOT/runs/perturb-XXXXXX") || [ -z "${cop[i]}" ]; then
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
