# fake_executor

Test-only executor double speaking the `agent_runtime_protocol` executor schema
with 4 deterministic fault injectors and an injected clock (zero sleeps, zero
polling loops).

## Purpose

- Provides `FakeClock`, `BarrierGate`, `FaultController`, `TailnetPortLab`, and
  `HostLeaseCoordinator` + `FakeExecutor` wrapping `coding_agent_worker::executor`.
- Proves regressions R1..R5, system scenarios 01, 02 (Tailnet A->B port reuse),
  03, 04, 05, 07, 11 (with negative controls), P22 wire conformance, and all 7
  executor adapter invariants.
- Ships a standalone CLI binary (`fake_executor`) speaking JSONL over stdio for
  L3/L6 acceptance harnesses.
