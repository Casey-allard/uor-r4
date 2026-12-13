# R4 deep review against the owner's 13 Dec mandate (record)

**Record, kept as delivered.** A read-only review of `Casey-allard/R4` written by a Claude session on 13 December 2026: the original pass at commit `f8a0db3` (01:59 ET) and an update at `dd958c2` (12:50 ET). It is copied here below the rule, unchanged except that one access-control finding about the live Studio API is withheld from this public copy (the owner has the full text), so the [R4 line page](../../README.md) and the [thesis errata](../../thesis-errata.md) can cite it. Nothing in R4 or on wick was changed by the review. The evidence folder holds its logs and the Cl(0,6) closure script; the small TypeScript and Rust parity harnesses it names (`bench.ts`, `parity.ts`, `parity_v8.ts`, `v8_parity_writer.rs`) are not copied. A newer commit, `dabab73` (13:03 ET), is covered on the R4 line page, not here.

---

# Update: newest push dd958c2 (13 Dec 2026, 12:50 ET)

One new commit since f8a0db3: dd958c2 "feat(core): add UORL v9 package integrity verification and headers" (18 files, +4,424). `git ls-remote` still shows dd958c2 as HEAD at the end of this pass. Wick's P0/diagnostic trainer commits (ec400ee…24ded28) are still not in r4: `gate1.rs` and `uor_r4_gate1.cu` last changed in 7252cc3 (12 Dec), and none of `--stop-at-step`, `--clip-norm`, `--turn-aligned`, `--router-ema`, `--diag-every` appear in r4. Those commits sit in the wick Claude Code session's own local git repo on the M1 (`~/gate2e-p0/uor-r4-native`), which it rsyncs to wick; that repo is separate from AI Studio's.

## What landed

| Area | What dd958c2 adds | Status now |
|---|---|---|
| Hopf weight code | `weight_codes.rs` (Rust) and `geometricWeightCodes.ts`: the 120-element 2I icosian codebook over Z[φ] with the exact 30 × 4 C4 coset split (30 S² base points × 4 fibre phases), a nearest-icosian quantizer and an add-only Z[φ] dot product. Also an E8 240-root lattice code as a rival. ENGINEERING_RULES rule 4 now names the Hopf code instead of bit-plane popcount, and lists v9 as forward-only and untrained. | Primitives built and tested; not wired. Nothing uses `weight_codes.rs` (no caller in v9, format, serving or trainer). The CUDA header `weight_codes_ste.cuh` has E8 quantizers only, no Hopf quantizer, and no trainer file includes it. No v10 tensor type. Nothing trained. |
| Bake-off (TS test, 64 × 256 random matrices) | Weight-reconstruction SQNR: bit-plane 2.25 bpw 7.3 dB; E8 2-level 2.75 bpw 11.1 dB; Hopf 2I 1-level 3.00 bpw 11.6 dB; Hopf 2-level 4.75 bpw 14.0 dB (Gaussian; heavy-tailed similar). | Measured, but on random matrices, not trained weights or model loss. Hopf 1-level costs 3.00 bpw with its gains (the Rust doc says 1.75), so 1 GB holds about 2.7B Hopf-coded weights, not the 3.2B of the sub-1GB tier. |
| Contract test (WO-04) | `uorlContractTest.ts` + tests: SHA-256 manifest check, greedy reply check, tokenizer stream check, and an optional hook for a real checkpoint (`UOR_CONTRACT_MODEL`). | The built-in greedy test compares the studio with its own first run, and the tokenizer test builds its expected stream with the same encoder it checks, so neither can catch a trainer/studio mismatch. The tokenizer check reads UORT as a 16-byte header + u32 ids; wick's real files are a 64-byte header + u16 ids, so it would misread them. The real-checkpoint hook would catch the v8 divergence if given the trainer's greedy log, but its default case has no expected reply and passes trivially. |
| Package integrity | SHA-256 of tokenizer, chat template, stop rule and weights in the v9 manifest; tamper test passes. Manifest now says `trained: false`, `weightEncoding: bitplane-2bit`. | Built and tested. More honest labels. |
| Chat template / stop rule | Native chat lane takes the template and stop sequences from the manifest. | Built (v9 only). |
| Threads | `server.ts` now sends COOP/COEP headers, so SharedArrayBuffer and WASM threads become possible. | Enabler only; the runner is still single-threaded on the page's main thread. |
| Scoreboard (WO-12) | `ScoreboardView` + receipt validator: renders imported `uor-eval-receipt/v1` JSON only, no hard-coded scores. | Built; empty until something writes receipts (no trainer emits them yet). |

## Re-run on dd958c2

| Check | Result |
|---|---|
| `cargo test --release` (core + serve) | 26/26 pass (3 new weight-code tests) |
| `cargo test` debug | 9 of 26 still panic (overflow at `model.rs:587`); the v9 pre-flight script still stops at step 1 |
| `bun test` weight codes, contract, receipts, v9 engine | 15 pass, 1 skip (the real-checkpoint hook), 0 fail |
| Rust v9 vs browser v9, 64 tokens | Still bit-identical |
| Rust v8 vs browser v8 | Still diverges at token 20 (`uorLutLoader.ts` unchanged) |

## Unchanged by dd958c2

The Cl(0,6) table in `v9.rs` and `uorLutWasmEngine.ts` (still not a group); the browser's v8 forward; v9 speed and per-token work; the 64-token window; the 4,096-token vocabulary; routing; one access-control finding (withheld, see the note above); hard-coded zero op counts in traces; the API still serving the random-weight v9 package (now labelled untrained in its manifest).

## Ranked gaps after dd958c2

1. Hopf code is built as primitives but not wired: no v10 tensor type, no Hopf quantizer in the CUDA trainer, no trained weights. (Was: absent.)
2. Per-token work at the sub-1GB shape is still ~50–200× too large for 10k tok/s; at 3.00 bpw the 1 GB budget also shrinks to ~2.7B weights.
3. The served Cl(0,6) table is still not a group.
4. Studio v8 forward still differs from the trainer; the new contract test can't detect this without a trainer greedy log, and its tokenizer check misreads real UORT files.
5. v19 trainer stability (wick), and wick's fixes are not in r4.
6. 64-token window, 4,096-token vocabulary.
7. Nested S³ / Lie growth / Cayley–Dickson still stubs or absent.
8. Self-knowledge and API: manifest labels are now honest; the self-knowledge constant in `v9.rs` still claims bit-planes and 10k tok/s, and the API still answers with the random package.
9. One access-control finding (withheld); debug test failures.

---

# Original review (f8a0db3)

# R4 deep review against the mandate (13 Dec 2026)

Reviewed: github.com/Casey-allard/r4 @ f8a0db3 (13 Dec 01:59 ET). Checked again with `git ls-remote` at the end of the review: still f8a0db3. No newer Hopf weight push from AI Studio. Diff since the studio review's 7e5b8b7: two commits, 6a5eaef (UORL v9 forward + WASM runner + C++ maths check) and f8a0db3 (API keys, trace redaction, native chat lane). R4-Laboratories has no newer mirror.
Wick: Claude Code session "Train_uor_r4_gpu.py on wick", newest events 13 Dec 15:42Z.

Review only. Nothing in the repo or on wick was changed. Scripts and logs are in `evidence/`.

## What I ran (this cloud VM: 4 vCPU, no GPU)

| Check | Result |
|---|---|
| `cargo test --release -p uor-r4-core -p uor-r4-cpu-serve` | 23/23 pass |
| Same in debug (what `run_gate2f_v9.sh` runs) | 9 of 23 panic: integer overflow at `model.rs:587` (seed hash multiply). The pre-flight script stops at step 1. |
| `verify_v9_math.cpp` | Passes all 4: gradcheck cos 0.999973, store-off recall 99/100, 32/32 QA overfit with L1→L2→L4. It is a float toy: vocab 64, d 32, dense float weights, its own Cl(0,6) table. |
| `bun test uorLutWasmEngine.test.ts` | 4/4 pass; toy package (161 KB) 8,305 tok/s one thread |
| Rust v9 vs browser v9 (same file, 64 tokens) | Bit-identical (`parity_rust.txt` = `parity_ts.txt`) |
| Rust v8 vs browser v8 (same Rust-written v8 file) | Diverge at token 20 (`parity_v8.ts`, `v8_parity_writer.rs`) |
| Cl(0,6) table as built in `v9.rs` and the browser engine | Not a group (`cl06_check.out`) |
| v9 speed, random weights, native one thread | 6m shape 522–631 tok/s; sub-1GB tier 49 tok/s. v8 at 6m on the same VM: 1,052 tok/s (wick measures v8 6m at 4.6–6k, so this VM is ~4–6× slower than wick). |
| v9 speed, browser engine under Bun, one thread | 6m shape 132 tok/s |

## Mandate, piece by piece

| Piece | Status | Evidence | What would close it |
|---|---|---|---|
| Hopf S³ → S² × S¹ Cl(0,6) weights, natively trained | Missing | All v9 projections (wq, wk, wv, wo, shared, 120 experts, readout) are `TernaryBitPlaneMatrix` {−1,0,+1} + row scale (`v9.rs:661-670`, written at `v9.rs:1251-1262`). ENGINEERING_RULES rule 4 still mandates bit-plane popcount. No Hopf weight code anywhere in Rust, CUDA or TS. Nothing in v9 is trained: the only v9 constructor is `new_deterministic` (`v9.rs:832`); no trainer writes v9; wick has no GPU time on v9 (Gate 2F dropped). | Hopf weight code spec + Hopf QAT in the trainer + a v10 tensor type + lookup kernel; change rule 4 (the Dec 13 decision) |
| Nested S³ with structured Lie growth (S³ groups in a bigger S³) | Stubbed | Three quaternion rotors coupled by fixed blends 0.15 and 0.08 (`v9.rs:454-482`); harmonics are S² harmonics of each base point; the S¹ fibre only scales amplitude 0.75–1.0 (`v9.rs:503-508`); no S³ (Wigner-D) harmonics. "Growth" is a static header mask `max_l` (`v9.rs:492-496`); a growth schedule exists only in the C++ toy. | Subgroup nesting (e.g. 2T ⊂ 2O ⊂ 2I or coset splits), S³ harmonics, and a growth schedule in the trainer |
| Cl(0,6) holonomy | Present but wrong, untrained | `Cl06Group::build` (`v9.rs:106-237`) and `getCl06Table` (`uorLutWasmEngine.ts:532-655`) generate from all seven octonion units and stop the search at 64. The set those generate has 128 elements. 1,872 of 4,096 products fall outside the 64 and are snapped to a "nearest" frame (`v9.rs:183-199`); 63 of 64 table rows are not permutations; associativity fails in 123,760 of 262,144 triples. The C++ check (`verify_v9_math.cpp:102-137`) and `algebra.ts` build the real group from the 15 bivectors, so the proof tests a different table from the one served. Generator choice is `token id mod 15` plus three bits (`v9.rs:1010-1016`), not learned. | Port the bivector construction into v9.rs and the TS engine; add closure, latin-square and associativity tests |
| Cayley–Dickson or SpiralCore attention, Kuramoto clock, extra bit | Partly present, untrained | Kuramoto clock with octave base frequencies and the free bit (sign of cos(θ−ψ)) is real (`v9.rs:325-391`); the bit enters scores as ±2048 (`v9.rs:1091`). ω and coupling start at 0 and are never trained. No Cayley–Dickson read anywhere. Attention is integer sparsemax over a 64-slot window per block (`v9.rs:40`, `1068-1108`). | Trainer support; Cayley–Dickson class read; test the free bit against a shuffled-bit null |
| No matmul, no softmax | Serving: met for float matmul and softmax. Training: not met | Serving uses argmax and integer sparsemax; no float. Integer multiply-accumulates remain in attention dots, rotor and SH projections. The v19 trainer uses softmax cross-entropy. | Decide whether integer MACs are allowed; keep the serving rule absolute |
| Over 10k tok/s in the browser | Contradicted at current shapes | Browser engine at 6m shape: 132 tok/s one thread (Bun). Native v9 sub-1GB tier: 49 tok/s here, roughly 200–300 on a wick-class core. The sub-1GB tier touches ~218M weights per token (~55 MB): dense wq/wk/wv/wo are 134M of that (32 blocks × 4 × 1024²). 10k tok/s at 55 MB per token needs ~550 GB/s. No COOP/COEP headers, so no WASM threads; the runner runs on the page's main thread; the "est 4T" figure is extrapolated. | Cut per-token active weights to a few MB (attention projections into Hopf/lookup code, smaller dense core); move the runner to workers with site isolation; measure on trained weights |
| DeepSeek V4.1 Flash-level capability | Missing | Best trained line is v19 (UORL v8, 6m): val NLL 2.786 at step 4,000, then collapses at ~5,400; Rung 3 chat fails. Context per block is 64 tokens in v9. Vocabulary is 4,096 tokens (1.86 bytes/token); the sub-1GB tier declares 32,768 with no tokenizer to match. | Trainer stability first (wick work), then the scale ladder |
| Under 1 GB from Hugging Face, served immediately | Format present, nothing to serve | v9 single file with embedded tokenizer + manifest round-trips (`v9.rs:1228-1490`); sub-1GB tier file is 804 MB; HF streaming + IndexedDB cache code exists (`uorLutWasmEngine.ts:1987-2140`). No v9 file on HF; newest native file there is gate1-v12 (UORL v4). | A trained file |
| Full self-knowledge | Stubbed, inaccurate | `STUDIO_SELF_KNOWLEDGE_QA` and `is_clean_english_qa` are used only by tests, never by a corpus pipeline. The text says "2-bit ternary bit-planes" and "over 10,000 tokens per second", neither true today. | Self-knowledge corpus with true statements, generated from receipts |

## Other findings

- **Studio cannot run trained v7/v8 files faithfully.** `forwardStepExactUorlV2` parses `wAttnV` and `wGate` (`uorLutLoader.ts:292-324`) but never uses them, has no v7 bounded-shift delta rule (Rust `model.rs:1048-1074`), uses the v5 residual limit 192 (Rust v8: 512), routes by position not the learned router, and applies the odd-mode speaker sign that v8 removed (`uorLutLoader.ts:787` vs `model.rs:1036`). Measured divergence at token 20 on a Rust-written v8 file. The native chat lane also prefills every prompt token as User and encodes with greedy longest-match BPE.
- **Routing regressed in v9.** v8's learned content router is gone; `route_h4_icosian_top2` (`lib.rs:271-308`) picks experts by dominant quaternion axis × 30 + sign bits + frame, mod 120. The comment calls it an icosian projection; it isn't one. Wick's v19 work shows the learned router is where training collapses, so this is a live design question, not just a regression.
- **API serves a random model as "uor-r4-uorl-v9".** `server.ts:345-370` boots `createDeterministicUorlV9Package()` (4 blocks, d 128, random weights) and answers `/api/v1/chat/completions` with it.
- **Telemetry is partly fixed values.** Traces hard-code floatOps, matmulOps, softmaxOps = 0 and split prefill/decode 30/70 (`nativeUorlChat.ts:252-300`, `server.ts:384-386`); tok/s counts prompt tokens.
- **Studio review items:** one access-control finding on the Studio API is withheld from this public copy and was reported to the owner. v7/v8 now parse (closed) but run the wrong maths (open, above).
- **Two code lines.** Wick's P0 and diagnostic trainer commits (ec400ee…24ded28) live in a local repo on the M1 (`~/gate2e-p0`), not in GitHub r4. AI Studio's v9 lives only in GitHub. Neither line trains v9.
- **Wick now:** paired v19 control vs EMA-router run to step 7,000 started 15:40Z, sequential, pre-registered collapse rule; ablation found turn-aligned batches alone cause P0's blow-up (all rows start "U","ser",":"), clip 1.0 costs 0.19 nats, EMA router neutral alone.

## Ranked gaps (what blocks the goal most first)

1. No Hopf-coded weights and no v9 trainer: every v9 mechanism is untrained, and the Hopf-code decision is not in the repo.
2. Per-token work at the sub-1GB shape is ~50–200× too large for 10k tok/s in a browser; dense attention projections dominate.
3. The served Cl(0,6) table is not a group; the passing proof checks a different table.
4. The studio can't reproduce the trainer's v8 output, so the one trained line can't be chatted with faithfully.
5. Trainer stability (v19 collapse at ~5,400) is still open on wick.
6. 64-token attention window, 4,096-token vocabulary, no matching 32k tokenizer.
7. Nested S³ / Lie growth / Cayley–Dickson are stubs or absent.
8. Self-knowledge not in any corpus and states untrue facts; telemetry and API label a random model as the model.
9. One access-control finding (withheld); pre-flight script fails in debug.

## Not read or not run

- No GPU here: CUDA trainer not built or run; nothing run on wick.
- Chrome V8 not available; browser speed measured under Bun (JavaScriptCore), which can differ from Chrome.
- Hugging Face file downloads not attempted; listing only.
- Did not read every UI component (App.tsx 5.4k lines, IDE, VM, terminal) in full; reviewed the model, serving, API and loader paths.
