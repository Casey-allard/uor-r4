# AR027c.1 — plane-local conditioning adjoint
Baseline: 9dc845acd47f97f5a751cf37a03939e084e91832 (AR027b).
Research-only candidate; no semantic promotion or new inference operations.
The input straight-through adjoint adds the angle chain term g_theta*w/2^17.
Plane-local finite differences preserve the original angular surrogate while reducing perturbation plane evaluations from 2048 to 64 per head.
Native Mac isolated rustc optimized harness: 7/7 tests passed, including both directions and fully saturated angles.
Input gradient predicted/finite difference: 52063/52031, -18415/-18388, 36718/36748, -20998/-20957.
Three 10000-head benchmark trials old/new ns: 6316/690, 6164/669, 6058/673. Median paired speedup 9.14x.
Sampled forward and angular gradient equality checked in both directions.
Limitations: isolated module harness, not full crate integration; rounding and clipping surrogate, not exact derivative; near-boundary and randomized qualification outstanding. No training or end-to-end throughput claim. Historical receipts unchanged.
