# claude-535: does the trunk return a told fact, with and without a causal read

Code: `crates/uor-r4-ste-train` (`ste-train synth`, `--read 1`, `--reply-only 1`). Training-only (D97).
All runs: d128, 2 layers, batch 64, lr 4e-3, 3,000 steps, ONE seed, CPU. Chance = 1/alphabet.
Task: K random key-value pairs, a query marker, one key; the answer is its value (scored at the last position).
Logs in `evidence/` (one JSON line per 250 steps).

| alphabet | K | arm | final accuracy | file |
|---|---|---|---|---|
| 512 | 4 | trunk as is | 0.25% | alpha512-k4-trunk-lr4e-3 |
| 512 | 4 | + read, gain 1 | 5.2% | alpha512-k4-read-gain1 |
| 512 | 4 | + read, gain 0.05 | 6.7% | alpha512-k4-read-gain0.05 |
| 512 | 4 | + read, gain 0.01 | 8.0% | alpha512-k4-read-gain0.01 |
| 32 | 4 | trunk as is | 22.7% | alpha32-k4-trunk |
| 32 | 4 | + read, gain 0.01 | 99.9% | alpha32-k4-read-gain0.01 |

Not done: 30,000+ steps, a learning-rate sweep, more seeds, a key-count curriculum, a check of the score denominator at init,
and an explicit one-step-shifted key. The read's key is computed from the layer input at the same position only; in layer 2 that
input already carries earlier tokens through layer 1's recurrence. Budget in Zoology (arXiv 2312.04927, App. E.2) is far larger.
