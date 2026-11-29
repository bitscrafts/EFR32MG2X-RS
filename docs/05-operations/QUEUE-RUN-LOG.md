# Queue log

One entry per runner invocation. What counts is the gate's verdict, not the worker's report.
- 2026-11-18T19:56:49Z **16:-[]C1** has no spec (docs/05-operations/QUEUE-ITEM-C1-one-core-moves.md) — the queue stopped, nothing was done.

## 2026-11-18T20:04:19Z — C1
move spi-core into the HAL and prove that only one copy exists
- worker: rc=1, 17s, log `_tmp/queue/worker.log`

## 2026-11-18T20:05:19Z — C1
move spi-core into the HAL and prove that only one copy exists
- worker: rc=1, 1s, log `_tmp/queue/worker.log`

## 2026-11-18T20:05:54Z — C2
the same move for i2c-core, with the check covering two cores
- worker: rc=1, 1s, log `_tmp/queue/worker.log`

## 2026-11-18T20:09:32Z — C1
move spi-core into the HAL and prove that only one copy exists
- worker: rc=1, 1413s, log `_tmp/queue/worker.log`
- 2026-11-29T01:00:35Z **QUEUE EMPTY** -- nothing to do; it is time to plan more items.
