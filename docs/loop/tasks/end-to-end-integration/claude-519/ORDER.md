# ORDER: end-to-end-integration, claude-519 (workstream E, unit E15 stage 3: split the FFN backward with cycle counters)

Lab: claude. Item: [End-to-end integration](../../../../roadmap/items/end-to-end-integration.md). Evidence: claude-517 REPORT (the counter method) and claude-518 REPORT (slot 2 shares after the key-gradient fix).

This unit changes no bar, status or scope of any milestone. It measures where the trainer spends time; it writes no production code. A fix, if any, is a separate ORDER with its own bars.

## Why

After claude-518 the largest section of the layer-loop backward is slot 2, the shared-`b_in` bilinear ReGLU FFN backward (section 2 of the layer backward in `bfy_v4_batch_fwd_bwd_kernel`): 34.1% of the loop at d512 l10 and 46.3% at d1024 l6 sk64 (claude-518 `statusg5`, last `PROF` line, slot 2 over the sum of the 13 slots). It is one block of code, so one number hides what is inside. The same hid the thread-0 key-gradient block inside the PKM backward in claude-517.

## What the section does (per layer, once per ReGLU branch)

1. `block_lifting_forward(s_buf1, b_in)`, then per branch: two `block_diag_out_forward` (up, gate), `reglu_forward_q15` per element, a third `block_diag_out_forward` (out). This re-runs the forward.
2. Per branch: `block_lifting_backward` of the out projection, then a per-element loop with `atomic_add_i64` into `g_out_diag`, `reglu_backward_q15`.
3. Per branch: two `block_diag_out_backward` (up and gate), each with its own gradient atomics.
4. `block_lifting_backward` of `b_in`, the residual add into `s_buf2`.

## Measurement

Add `PROF_MARK` counters (the claude-517 method: `clock64` by thread 0 after `__syncthreads`, accumulated per block, printed by block 0; `UOR_BFY_PAIR=0`) at these boundaries inside section 2 and report each as a share of the layer-loop backward and of slot 2:

- **F1** step 1: forward re-run (`b_in` lifting, up, gate, ReGLU, out forward).
- **F2** step 2: out-projection `block_lifting_backward` and the per-element loop (atomics and `reglu_backward_q15`).
- **F3** step 3: the two `block_diag_out_backward` calls.
- **F4** step 4: the `b_in` `block_lifting_backward` and the residual add.

Also report, with `ptxas -v` on the counter build, the spill stores (the 1,950 B of claude-518 is the reference), and the number of `__syncthreads()` executed per layer in each of F1 to F4 (counted from the source, not timed).

Shapes: d512 l10 sk32 batch 64 and d1024 l6 sk64 batch 64, 655,360 tokens, `UOR_BFY_PAIR=0`, one clean 4090 (Wick when no other job is on it, else a rented 4090), two runs each. The counter build must give the same model sha as the plain build (`b54e0ce51e0c9627`, `f4e20fb83406a9a4`) and the same tok/s within 0.5%.

## Decision rule (set before the build)

- If one of F1 to F4 is at least 40% of slot 2 (so at least about 14% of the loop at d512 and 18% at d1024), the next ORDER targets that block and must predict its speed-up from the share, as claude-517 did.
- If no block is at least 40%, the FFN backward is spread over many small barriers; the report says so and the next ORDER is about barrier count (fusing steps), with the per-layer barrier counts as its baseline.
- If F1 (the forward re-run) is the largest, the report also sizes what caching the forward values would cost in memory per sequence (the memory-free backward is a design choice, so this is a sizing only, not a proposal).

## Bars

- **M1 counter build is honest:** same model sha as the plain build at both shapes; tok/s within 0.5%.
- **M2 shares add up:** F1 to F4 plus the unmarked remainder equal slot 2 within 1%.
- **M3 reproducible:** the two runs per shape give shares within 2 percentage points.

## Compute

One 4090 for about 30 minutes (Wick or about $0.5 rented).
