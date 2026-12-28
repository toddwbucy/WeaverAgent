# The first install of a template's state

`frame.py` makes the standard input of admin's `install-state` for a new agent, from a
folder of `templates/`. It checks each file against the digest the template's list names,
then writes what `templates/README.md` says an install carries: the prompt, one route to
the template's loop, the template's queries as rows, and the other tables empty.

    python3 -I -B tools/template-install/frame.py templates/chat/1 \
        --caller-uid "$(id -u weaver-gatecon)" --approved-by WHO --approved-at WHEN > state.frame
    sudo /opt/weaver/bin/weaver-admin install-state AGENT < state.frame

- **`WHO` has no default.** It is the person who approved the queries and the route, and
  `WHEN` is when they did, in UTC to the second. Both go into the agent's rows.
- **An install replaces all of state**, so this is for an agent that has none yet. The
  agent is unloaded, its schema and its loop are laid
  (`deploy/HowToDeployANewAgent.md` section 4).
- Standard error says what the frame holds: the template and its digest, the loop's name
  and cap, the settings to make the agent with, and the rows of each table.

`crates/weaver-admin/src/prompt_seed/tests.rs` gives the output to admin's own checks.
