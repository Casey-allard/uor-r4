# claude-535 recall ladder on Wick: after stage a-B

Written by publish.sh at 2026-12-08T01:36:43Z. Arms: A = trunk, B = trunk + read, C = trunk + read with shifted key.
d128, 2 layers, batch 64, eval every 100 steps on 2000 samples; UOR_READ_GAIN=0.01 on B and C. Synthetic test, one binary: commit f31774dcf.
status is the exit code from chain.log, or 'running'. Raw logs: wick:/mnt/plexpool/uor-r4-archive/c535/runs/<run>.jsonl

| run | status | last step | acc | loss | first step acc>0.5 | first step acc>0.99 |
|---|---|---|---|---|---|---|
| B-recall-k4-a512-lr1e-2-s1 | rc=0 | 30000 | 0.0065 | 1.2760409116744995 | none | none |
| B-recall-k4-a512-lr1e-2-s2 | rc=0 | 30000 | 0.0195 | 1.249497890472412 | none | none |
| B-recall-k4-a512-lr1e-2-s3 | rc=0 | 30000 | 0.0305 | 1.2711293697357178 | none | none |
| B-recall-k4-a512-lr1e-4-s1 | rc=124 | 28800 | 0.9815 | 0.05958962440490723 | 8000 | none |
| B-recall-k4-a512-lr1e-4-s2 | rc=124 | 27900 | 0.4385 | 0.680700957775116 | none | none |
| B-recall-k4-a512-lr1e-4-s3 | rc=124 | 27600 | 0.2315 | 0.7479161024093628 | none | none |
| B-recall-k4-a512-lr2.2e-3-s1 | rc=0 | 30000 | 0.2225 | 0.9344321489334106 | none | none |
| B-recall-k4-a512-lr2.2e-3-s2 | rc=0 | 30000 | 0.947 | 0.11793534457683563 | 12200 | none |
| B-recall-k4-a512-lr2.2e-3-s3 | rc=0 | 30000 | 0.247 | 0.8564279079437256 | none | none |
| B-recall-k4-a512-lr4.6e-4-s1 | rc=0 | 30000 | 0.9075 | 0.08007526397705078 | 10500 | none |
| B-recall-k4-a512-lr4.6e-4-s2 | rc=0 | 30000 | 0.2355 | 0.8041641116142273 | none | none |
| B-recall-k4-a512-lr4.6e-4-s3 | rc=0 | 30000 | 0.9505 | 0.0722905844449997 | 10100 | none |
| C-recall-k16-a512-lr4.6e-4-s1 | rc=124 | 20500 | 1.0 | 4.76837158203125E-7 | 300 | 600 |
| C-recall-k16-a512-lr4.6e-4-s2 | rc=124 | 20700 | 1.0 | 0.0 | 400 | 700 |
| C-recall-k16-a512-lr4.6e-4-s3 | rc=124 | 21400 | 1.0 | 4.76837158203125E-7 | 300 | 600 |
| C-recall-k32-a512-lr4.6e-4-s1 | rc=124 | 23000 | 1.0 | 4.76837158203125E-7 | 400 | 600 |
| C-recall-k32-a512-lr4.6e-4-s2 | rc=124 | 22800 | 1.0 | 0.0 | 400 | 600 |
| C-recall-k32-a512-lr4.6e-4-s3 | rc=0 | 30000 | 1.0 | 0.0 | 400 | 600 |
| C-recall-k4-a512-lr1e-2-s1 | rc=0 | 30000 | 1.0 | 0.0 | 300 | 2400 |
| C-recall-k4-a512-lr1e-2-s2 | rc=0 | 30000 | 1.0 | 0.0 | 300 | 2500 |
| C-recall-k4-a512-lr1e-2-s3 | rc=0 | 30000 | 1.0 | 0.0000019073486328125 | 300 | 3000 |
| C-recall-k4-a512-lr1e-4-s1 | rc=0 | 30000 | 1.0 | 0.0 | 500 | 600 |
| C-recall-k4-a512-lr1e-4-s2 | rc=0 | 30000 | 1.0 | -2.384185791015625E-7 | 400 | 600 |
| C-recall-k4-a512-lr1e-4-s3 | rc=0 | 30000 | 1.0 | 2.384185791015625E-7 | 500 | 600 |
| C-recall-k4-a512-lr2.2e-3-s1 | rc=0 | 30000 | 1.0 | 0.0 | 300 | 900 |
| C-recall-k4-a512-lr2.2e-3-s2 | rc=0 | 30000 | 1.0 | 9.5367431640625E-7 | 400 | 1300 |
| C-recall-k4-a512-lr2.2e-3-s3 | rc=0 | 30000 | 1.0 | 0.0 | 400 | 1100 |
| C-recall-k4-a512-lr4.6e-4-s1 | rc=0 | 30000 | 1.0 | 0.0 | 200 | 400 |
| C-recall-k4-a512-lr4.6e-4-s2 | rc=0 | 30000 | 1.0 | 0.0 | 200 | 400 |
| C-recall-k4-a512-lr4.6e-4-s3 | rc=0 | 30000 | 1.0 | 0.0 | 200 | 400 |
| C-recall-k64-a512-lr4.6e-4-s1 | rc=1 | 9100 | 1.0 | 8.742063073441386E-7 | 600 | 900 |
| C-recall-k64-a512-lr4.6e-4-s2 | rc=1 | 8900 | 1.0 | 0.000001430511474609375 | 500 | 700 |
| C-recall-k64-a512-lr4.6e-4-s3 | rc=1 | 9100 | 0.9995 | 0.0 | 500 | 700 |

## Last 30 lines of chain.log

```
2026-12-07T23:12:58Z RUN_DONE C-recall-k64-a512-lr4.6e-4-s1 rc=1 sec=323 last_step=9100 acc=1.0 loss=8.742063073441386E-7 first50=600
2026-12-07T23:12:58Z RUN_ERR C-recall-k64-a512-lr4.6e-4-s1: Error: DriverError(CUDA_ERROR_OUT_OF_MEMORY, "out of memory") 
2026-12-07T23:12:58Z RUN_START C-recall-k64-a512-lr4.6e-4-s2
2026-12-07T23:18:09Z RUN_DONE C-recall-k64-a512-lr4.6e-4-s2 rc=1 sec=311 last_step=8900 acc=1.0 loss=0.000001430511474609375 first50=500
2026-12-07T23:18:09Z RUN_ERR C-recall-k64-a512-lr4.6e-4-s2: Error: DriverError(CUDA_ERROR_OUT_OF_MEMORY, "out of memory") 
2026-12-07T23:18:09Z RUN_START C-recall-k64-a512-lr4.6e-4-s3
2026-12-07T23:23:27Z RUN_DONE C-recall-k64-a512-lr4.6e-4-s3 rc=1 sec=318 last_step=9100 acc=0.9995 loss=0.0 first50=500
2026-12-07T23:23:27Z RUN_ERR C-recall-k64-a512-lr4.6e-4-s3: Error: DriverError(CUDA_ERROR_OUT_OF_MEMORY, "out of memory") 
2026-12-07T23:24:15Z STAGE_DONE priority-k64
2026-12-07T23:24:17Z PRIORITY_END: chain.sh 1321111 resumed
2026-12-07T23:24:17Z RUN_START B-recall-k4-a512-lr4.6e-4-s1
2026-12-07T23:24:32Z RUN_START B-recall-k4-a512-lr4.6e-4-s2
2026-12-07T23:24:47Z RUN_START B-recall-k4-a512-lr4.6e-4-s3
2026-12-07T23:41:10Z RUN_DONE B-recall-k4-a512-lr4.6e-4-s1 rc=0 sec=1013 last_step=30000 acc=0.9075 loss=0.08007526397705078 first50=10500
2026-12-07T23:41:32Z RUN_DONE B-recall-k4-a512-lr4.6e-4-s2 rc=0 sec=1020 last_step=30000 acc=0.2355 loss=0.8041641116142273 first50=none
2026-12-07T23:41:43Z RUN_DONE B-recall-k4-a512-lr4.6e-4-s3 rc=0 sec=1016 last_step=30000 acc=0.9505 loss=0.0722905844449997 first50=10100
2026-12-07T23:42:57Z RUN_START B-recall-k4-a512-lr2.2e-3-s1
2026-12-07T23:43:12Z RUN_START B-recall-k4-a512-lr2.2e-3-s2
2026-12-07T23:43:27Z RUN_START B-recall-k4-a512-lr2.2e-3-s3
2026-12-07T23:59:46Z RUN_DONE B-recall-k4-a512-lr2.2e-3-s1 rc=0 sec=1009 last_step=30000 acc=0.2225 loss=0.9344321489334106 first50=none
2026-12-08T00:00:11Z RUN_DONE B-recall-k4-a512-lr2.2e-3-s2 rc=0 sec=1019 last_step=30000 acc=0.947 loss=0.11793534457683563 first50=12200
2026-12-08T00:00:21Z RUN_DONE B-recall-k4-a512-lr2.2e-3-s3 rc=0 sec=1014 last_step=30000 acc=0.247 loss=0.8564279079437256 first50=none
2026-12-08T00:05:53Z RUN_START B-recall-k4-a512-lr1e-2-s1
2026-12-08T00:06:08Z RUN_START B-recall-k4-a512-lr1e-2-s2
2026-12-08T00:06:23Z RUN_START B-recall-k4-a512-lr1e-2-s3
2026-12-08T00:22:41Z RUN_DONE B-recall-k4-a512-lr1e-2-s1 rc=0 sec=1008 last_step=30000 acc=0.0065 loss=1.2760409116744995 first50=none
2026-12-08T00:23:06Z RUN_DONE B-recall-k4-a512-lr1e-2-s2 rc=0 sec=1018 last_step=30000 acc=0.0195 loss=1.249497890472412 first50=none
2026-12-08T00:23:16Z RUN_DONE B-recall-k4-a512-lr1e-2-s3 rc=0 sec=1013 last_step=30000 acc=0.0305 loss=1.2711293697357178 first50=none
2026-12-08T01:36:11Z STAGE_DONE a-B
2026-12-08T01:36:11Z WAIT before A recall 4 512 1e-4 1 30000: other_gpu_pids=[2425183 ] free_mib=23530
```
