# Carrying a preload to the replay's door

A replay is a diagnostic load, and its state member waits for the record at a socket,
`<territory>/state/preload.sock`, in the member's own room. WeaverAnalysis writes the
preload to its standard output and dials nothing. `carry.py` takes that stream to the socket
(`docs/crates/contracts/weaver-analysis-state-contract.md` section 2).

    weaver-analysis preload RECORD - --diagnostic --through RUN:TURN --as SESSION > replay.preload
    sudo python3 -I -B tools/replay-carry/carry.py TERRITORY/state/preload.sock < replay.preload

- **Run it beside the load.** The load's replay waits for the preload to end, and the door
  answers only while that load stands. `--wait SECONDS` (120) is how long it is looked for,
  and after 3 seconds without one it says so and names the path.
- **The socket file stays after the unload.** No one listens on it, and the next replay's
  member removes it before it stands its own.
- **It runs as root**, since the member takes a preload from no other account.
- **A preload that died is never sent.** The whole stream is read first, and one that is
  cut, has no seal or holds a line the member would drop exits 2 with nothing sent.
- **Exit 0 says that the member read the whole stream**, and prints the session and the
  count of events it read. The member answers nothing on this door, so it is the replay's own
  record that says what landed. `SESSION` must be the declaration's own, or the replay
  finds nothing and waits until its bound.

    python3 -I -B tools/replay-carry/test_carry.py
    unshare --map-root-user python3 -I -B tools/replay-carry/test_carry.py --member PATH/weaver-state
