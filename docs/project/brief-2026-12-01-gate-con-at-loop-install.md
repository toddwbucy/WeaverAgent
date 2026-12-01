# Brief: gate-con enrolled at the loop's install

**Filed:** 2026-12-01. **Base:** `act/gate-con-at-loop-install`, on `main` at
`2fbe324a`.
**Authority:** the operator's rulings of 2026-11-25, quoted below, and the planning
seat's decisions of 2026-11-30 and 2026-12-01. Each is marked, and each of the planning
seat's stands until the operator overrules it.

## The rulings

1. "Pairing is admincon only" (the operator's, 2026-11-25).
2. Gate-con "is not started, enrolled or tested at pairing. It is created at loop
   install, with its config." (the operator's, 2026-11-25, as Weaver Web's Spec section
   8.2 quotes it).
3. The connectors start under the operator's provisioning, never under admin
   (WeaverAgent's standing rule, `CLAUDE.md`).

## What stands before the act

- **Weaver Web has built both box commands** (its Spec section 8.2):
  - `gate-con request`, as root, makes the connector's key into a new file of the
    connector's group at 0640 and prints a `request` line carrying a PKCS #10 request;
  - `gate-con adopt`, unprivileged, checks the console's answer against the request's
    key and writes the connector's config, naming the key file it never opens.

  The Spec says a fixed root program of the appliance's lays adopt's output, "its name
  and paths being the appliance's".
- **Nothing on the agent's side runs them.** `deploy/create-agent.sh` lays the box
  account `weaver-gatecon`, adds it to the agent's gate group and writes its uid as the
  gate's access rule. No key, request, config or unit is made.
- **Measured on 2026-12-01** at Weaver Web `b64b65e4`:
  - the request line is 364 to 368 bytes;
  - the answer `adopt` reads is a JSON object within Weaver Web's own bound of 64 KiB;
  - the config `adopt` writes lacks `gate_socket`, which gate-con requires and which is
    added at the install.

## Decisions that stand

| # | Decision | Whose |
| --- | --- | --- |
| 1 | Admin's root program runs Weaver Web's `gate-con request` and `gate-con adopt`, the binary judged root-owned as the SPU is. No key is made in Rust | the planning seat's, 2026-11-30 |
| 2 | Gate-con's service is started by a `.path` unit with `PathExists=` on its config, laid by Weaver Web's install, so the service starts when the config appears. A `ConditionPathExists=` alone is read only when a start job runs, so a service started at the install before an adopt would skip and nothing would start it after. Admin starts no unit | the planning seat's, 2026-11-30, the activation named 2026-12-01, carried to Weaver Web |
| 3 | The enrollment is two asks of their own, outside `install_loop`, at a new contract version 3, asked by the console after a loop lands while the row's gate plane reads not enrolled. The console enrolls at its first loop install, so an agent on its creation default has no gate until the operator installs a loop from the console. That reading is open, and the Spec says so | the planning seat's, 2026-11-30 |
| 4 | The gate-group membership stays at creation. The planning seat's decision of 2026-11-30 moved it to the adopt, but admin's inventory refuses a declaration whose `allowed-uids` name a uid outside the gate group (`weaver-admin-Spec` section 6, `inventory.rs`), and the access rule names gate-con's uid from the creation on. So moving it would refuse every validate and load before an enrollment, the creation default's first load included | the Executor's finding of 2026-12-01, accepted by the planning seat, which withdrew its decision of 2026-11-30 |
| 5 | A second loop install with gate-con enrolled asks neither. Rotation stays Weaver Web's open item | the planning seat's, 2026-11-30 |
| 6 | Admin's config root gains three keys: `gate-con-binary`, judged root-owned as `spu-binary` is; `gate-con-config`, the path Weaver Web's unit reads; and `gate-con-key`. `create-agent.sh` writes them from the stack record. The contract names no path | the planning seat's, 2026-12-01 |
| 7 | Admin appends `gate_socket` alone to adopt's config. `local_address` is open: gate-con dials by the machine's routes until a later ruling places it | the planning seat's, 2026-12-01 |
| 8 | The adopt's frame carries the console's answer exactly as sent, with `gate` required and `admin` absent. Admin judges the bound and that the bytes are one JSON object, never the members, so admin's side does not move whichever way Weaver Web cuts its grammar | the planning seat's, 2026-12-01, carried to Weaver Web |

## The children

Each child carries its tests and perturbations, the perturbations run in a scratch
worktree. Every gate runs in full on each code child's head.

1. **This brief.** No test.
2. **G1. The contract and the Specs**, documents only, so the code children conform to a
   merged text:
   - the operator contract's version 3 (a new section 8.11), with sections 2, 8, 8.2,
     8.3, 8.7, 8.8, 8.10 and 9;
   - `weaver-admin-Spec` sections 2, 4 and 9: the two root lines, their steps and
     refusals, and the three keys;
   - `weaver-admin-PRD` section 7.4.
3. **G2. The root program's `gate-request` and `gate-adopt`**, against a stub gate-con:
   the binary's judgment, the key and request kept, adopt run as the connector's
   account, `gate_socket` appended, the config laid atomically, and every refusal.
4. **G3. The service's version 3:** both asks, the frame reused for `gate_adopt` at its
   own bound, both grants, and the state table's rows.
5. **G4. The deploy scripts:**
   - `create-agent.sh` writes the three keys and grants the two lines;
   - the take-down and `decommission.sh` remove what the enrollment laid;
   - the install tuple records the binary.
6. **G5. A live run on an appliance**: the console signs a real request, the answer
   crosses admin-con, gate-con starts on its config, and one turn goes through it.

## Out

- A key made by admin itself.
- A unit started by admin.
- `local_address`.
- Rotation, revocation and re-enrollment.
- An enrollment at creation.
- Any change to `install_loop` or `loop`.
