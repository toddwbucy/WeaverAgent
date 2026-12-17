# Brief: the trace streams to Weaver Web, its one customer (2026-12-17)

On the operator's approval of 2026-12-17, the trace stops being a file on the agent's
machine. It streams out of the agent through the standing weaver-admin service and the
admin connector to Weaver Web, which catches it, stores it and catalogs every agent's
traces. This act writes documents only. The code follows in its own act.

## The operator's words, which bound the design

- **No disk while the agent runs** (the operator's ruling of 2026-12-15). A trace file is
  a disk write in every turn, so it goes.
- **The catcher carries the load.** "I would rather put the onus on the catcher to catch
  the ball once the ball is thrown." In normal running the agent never waits on Weaver
  Web or its disk.
- **Weaver Web decides what is kept.** "the decision to hold on to a trace is done in
  weaverweb now NOT at the agent level." Every agent sends its trace. The agent has no
  switch that turns the trace off, no sink that discards it and no retention setting.
  This replaces the ruling of 2026-11-15 (the trace's destination a field set at
  creation) and the trace's place on the state drive (2026-11-26).
- **The appliance dials out.** Weaver Web never calls in (the two planes ruling).

## The design

- **The custodian is the weaver-admin service.** It already stands from boot under its
  own account, apart from every agent's, and is already the trace's one reader. It now
  holds each agent's trace in RAM, in a fixed buffer, instead of a relay reading a file.
  Weaver Web sets each agent's buffer size, under a ceiling the service's own
  configuration names.
- **The intake.** Admin's start step, as root, opens a connection to the service's
  socket under a new purpose, `intake`, which the service admits from root alone. It
  hands that connected socket to the worker as the record's sink, where it handed the
  opened trace file before. The worker's recorder writes its lines into it unchanged.
  The agent cannot read its record back: the service sends the worker nothing on that
  socket but two flow lines, `hold` and `go`.
- **The feed.** For each agent, the service numbers every line it takes and chains it to
  the line before by sha256, in one feed per agent for the life of the service's
  instance. The service writes a line of its own where a run begins, where it ends, where
  lines were lost and where the full-buffer setting changed. Weaver Web sees a gap or an
  edit as a break in the numbers or the chain.
- **The catch.** The connector opens a trace connection, names the first line it wants,
  and reports each line Weaver Web has stored as taken. The service frees a line once it
  is taken, and sends any line still held again when asked by its number.
- **A full buffer.** By default the agent holds: the service tells the worker to take no
  new turn until Weaver Web catches up, and loses nothing. The other setting marks the
  gap and goes on: the lines that do not fit are dropped, and one line says how many.
  Weaver Web owns the setting and the buffer's size for each agent and sends them down
  through the connector. The agent only obeys them.
- **The unload hash.** The hash of the line that ends a run is the chain's last hash for
  that run, and it joins the hashes Weaver Web records at each unload (the operator's
  ruling of 2026-12-12).
- **The filter into state does not change.** The recorder feeds the state member's tee
  as it does today.

## What retires

The trace file in the territory, the trace door (`trace.sock`), the trace relay and its
account, the `trace-reader` role, the trace group, the declaration's `trace-sink` with
its file, pipe and socket kinds, and the relay's wire (the trace request, the header,
the heartbeat and `truncated`). A declaration that still names `trace-sink` refuses
`ConfigInvalid` naming it, as a retired `[restore]` does.

## The documents

- `weaver-admin-operator-contract` section 8.5 states the feed's wire, which Weaver Web's
  catcher is written against. Sections 0 to 3, 8.1, 8.2, 8.7 and 8.10 follow it.
- `weaver-admin-Spec` sections 5 and 6 state the intake and the custodian, and the
  relay's text is removed.
- `weaver-admin-harness-contract` states the sink the worker receives and the two flow
  lines. `weaver-harness-Spec` states the hold at a turn's start.
- `weaver-trace-PRD` and `weaver-trace-Spec` state what is lost and where, and the writer
  to a socket.
- `weaver-types-Spec` retires `trace-sink` and the relay's wire.
- Every other contract, Spec, PRD and runbook that states the old path is swept, each
  change named in the pull request.

## How

Documents only, under 100 files. The draft pull request's base is
`act/s15-floor-store-admin-gate`, since the contracts it changes moved in that act. It
is retargeted to `main` after that act lands.
