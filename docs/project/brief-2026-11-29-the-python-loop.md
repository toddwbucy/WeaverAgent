# Brief: the Python loop, and weaver-admin opened just enough

**Filed:** 2026-11-29. **Base:** `act/the-python-loop`, on the head of
`act/the-admin-accounts` at `61df7a6d` (#667), which holds the service, its contract
and `create-agent.sh`'s rule that this act changes. When #667 reaches `main`, this act's
base pull request is retargeted to `main`.
**Authority:** the operator's words of 2026-11-29, quoted below, and the planning seat's
decisions of the same day. Each is marked.

## The rulings

1. "Loops are Python. The compiled-loop fallback is dropped for this release. Compiling
   a loop to Rust is a candidate for a second major release." (the operator's). This
   supersedes 73 (c) and 73 (f) of the loop briefs: the identity run between the
   compiled loop and the wire loop is no longer the gate.
2. "we need this fully functional BEFORE we move further on the loop" (the operator's,
   accepting the planning seat's proposal): today's loop as wires becomes the product's
   **default loop**, shipped with the stack and laid as `/etc/weaver/<agent>/loop/wires.py`
   whenever an agent is laid, so every agent runs a Python loop from its first load.
   Then the compiled loop goes.
3. "It's time to open up Weaver admin just enough for what we need it to work." (the
   operator's): the loop goes in through the weaver-admin service, and the trace comes
   out through it to the agent's page.
4. "On the loop one, it needs to be in and out." (the operator's): Weaver Web reads the
   agent's loop as well as putting one in.
5. "yes on the code cleanup" (the operator's, on the dormant `flow/` and
   `foundation*.rs`): both are removed, and foundation is not re-declared.

## Decisions that stand

| # | Decision | Whose |
| --- | --- | --- |
| 1 | One contract amendment, version 2, adds two control asks sharing section 8.2's reserved frame, used both ways: `install_loop` (an ask line naming `length` and `sha256`, then the bytes) and `loop` (an answer line naming `length`, `sha256`, `bytes` and `laid`, then the bytes, or `none`). The bound is the 256 KiB `loop_folder::judge` holds. | the planning seat's |
| 2 | Two fixed root lines, `weaver-admin install-loop <agent>` (the text on standard input, under the run lock) and `weaver-admin read-loop <agent>` (no lock, writes nothing), in the agent's sudo rule beside the eight. `grants` names ten. | the planning seat's |
| 3 | The read goes through the root program: the service's account holds neither the agent's own group nor root, and `loop/` is root's, grouped to the agent, 0750. | the planning seat's, on ruling 4 |
| 4 | `create-agent.sh` lays the default loop through `install-loop`, so the modes, the ACL check and the judge are one code path. | the planning seat's |
| 5 | An update never re-lays an agent's loop. | the planning seat's lean, standing unless the operator says otherwise |
| 6 | The trace's record of a loop is the `load` event's composer (`file`, `sha256`), and the install's record is one `admin.log` line. A read records nothing. | the planning seat's lean, standing unless the operator rules a new kind |
| 7 | No reload verb, no removal of a loop, no list of the folder, no history of loops. A reload is unload, then load. | the planning seat's |
| 8 | Agents laid before the laying child are taken down and laid again, by the ruling of 2026-10-08. | the operator's (2026-10-08) |

## The children

Each child carries its tests and perturbations, the perturbations run in a scratch
worktree.

1. **This brief.** No test.
2. **L1. The default loop's own test.**
   - `tests/fixtures/loop-wires-today.py` moves to `loop-runner/default-wires.py`.
   - An `#[ignore]` recorder beside the cross test writes each case's inputs, compose's
     records and its answer to `tests/fixtures/default-loop-expected.json`, run once at
     the child's head, its sha256 in the body.
   - `tests/default_loop.rs` runs the file through `runner.py` and the relay against a
     seat that answers from those inputs, and compares the records whole. It reaches no
     compiled loop, so it stands after L5.
   - Perturbations in the file: `RECALL_TURNS`, the pressure ratio, a word of
     `CONTINUITY`, the independent branch, `QUOTE_BOUND`.
3. **R1. The Specs.** The operator contract to version 2: the reserved frame both ways,
   both asks, the ten grants, section 8.8's state table rows for an ask carrying bytes
   and an answer carrying bytes, 8.9 and 8.10. `weaver-admin-Spec` for `install-loop`,
   `read-loop` and their refusals. The harness Spec for the default loop and the no-loop
   refusal. Documents only, so the code children conform to a merged Spec.
4. **R2. The root program's `install-loop` and `read-loop`.** The judge on every
   result, an atomic replace, the admin.log line, and each refusal.
5. **L2. The default loop laid at creation,** through `install-loop`, after the
   admission. The sudo rule gains both lines. The deployed copy and the tuple name the
   file.
6. **R3. The service's version 2.** Both asks: frame, bound, grant, sudo, and the root
   program's header checked against its bytes before anything is forwarded.
7. **L3. The carry carries the loop:** the runner, the board and the default loop. Its
   place follows the carry act.
8. **L4. A serving load with no loop is refused,** by admin's inventory and by the
   worker. The diagnostic binding is unchanged.
9. **The clone proof:** an agent laid on a fresh clone of the appliance runs the
   default loop, a changed loop goes in and is read back, and the trace reaches the
   agent's page.
10. **L5.** The compiled loop, `entry` and `dev_loop/foundation*.rs` removed.
11. **L5b.** `flow.rs` and `flow/` removed, beside L5. Before either removal, every
    caller and every document that names them is listed, with the lines and tests
    removed.
12. **L6.** identity-run removed, but for `take-down.sh`.
13. **L7.** The documents swept, with a corpus grep for "compiled loop", "identity
    run", "dev_loop", "no Python", "foundation cutover" and `flow` as a module.

## What waits

- Weaver Web's admin-con side of both asks and of the live trace pane. The clone
  proof's install step runs with a test client of the socket until it lands, and its
  trace step waits for it.
- The carry act, for L3's place.
