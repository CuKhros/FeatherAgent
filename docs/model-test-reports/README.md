# Local Model Test Reports

This directory preserves Windows real-machine reports that contain reusable local-model evaluation data. It is a curated evidence set, not a dump of every regression report.

## What is included

A report is included when it contains at least one of the following:

- a controlled comparison between a bare local model and the same model running inside FeatherAgent;
- per-task scores, wall-clock timings, output lengths, or repeat counts that can be re-checked;
- a multi-run behavioral trace of the local `guide` / `exec` / `judge` models, with model names, temperatures, status, and failure reasons.

Reports that only contain build/UI defect checklists are intentionally excluded. Their value is regression history, not model evaluation data.

## Test environment

| Item | Value |
|---|---|
| Machine | Windows x64 real machine |
| Runtime | Ollama 0.32.9 |
| Exec model | Varies by report; rc.4.9 compares eight local models |
| Guide / judge model | `qwen2.5-coder:7b` |
| Transport | Local Ollama HTTP API; proxy configured explicitly during the runs |

## Curated reports

| Report | Main model data | Why it is kept |
|---|---|---|
| [v1.2.1-rc.2](reports/Windows真机复测报告-v1.2.1-rc.2.md) | First real-model review-gate run: 4B-only 3/3 degraded; 7B guide/judge + 4B exec reaches 3 rounds but is unapproved | Establishes the initial real-model failure mode |
| [v1.2.1-rc.2.1](reports/Windows真机复测报告-v1.2.1-rc.2.1.md) | 7B guide/judge + 4B exec reaches `approved` in 2 rounds | First successful real-model gate, and the `must_include` sentence-copy problem |
| [v1.2.1-rc.3](reports/Windows真机复测报告-v1.2.1-rc.3.md) | 4/4 degraded after a stricter rubric schema | Shows that a stricter grader can exceed a 7B model's schema capability |
| [v1.2.1-rc.3.1](reports/Windows真机复测报告-v1.2.1-rc.3.1.md) | 3 runs: 1 approved, 2 unapproved; `min_points` false negatives | First balanced real-model gate result |
| [v1.2.1-rc.3.5](reports/Windows真机复测报告-v1.2.1-rc.3.5.md) | TCP task approved 2/2, both in round 1 with no judge call; S3 5/5 triggered; t6 4/5 single-call | Cleanest low-cost review-gate pass |
| [v1.2.1-rc.3.6](reports/Windows真机复测报告-v1.2.1-rc.3.6.md) | 4 malformed-call attempts, 3 recovered by `model.retry`; one exhausted after repeated empty responses | Measures retry value on a small model |
| [v1.2.1-rc.4](reports/Windows真机复测报告-v1.2.1-rc.4.md) | Review-gate ON/OFF multi-task A/B: OFF 3/4 and 1/4; ON 0/4 and 0/4; ON 3.2–4.2× slower | Quantifies gate cost and 4B variance |
| [v1.2.1-rc.4.1](reports/Windows真机复测报告-v1.2.1-rc.4.1.md) | Four task classes, 4 points each: 15/16 vs 15/16; 49 s vs 104 s | Controlled bare-vs-FA comparison |
| [v1.2.1-rc.4.2](reports/Windows真机复测报告-v1.2.1-rc.4.2.md) | Seven-question exam, 24 points: 24/24 vs 17/24; 143 s vs 332 s | Larger mixed-task comparison, including two bare-model empty responses |
| [v1.2.1-rc.4.3](reports/Windows真机复测报告-v1.2.1-rc.4.3.md) | Seven-question exam, 24 points: 22/24 vs 11/24; 123 s vs 335 s; bare Q4–Q7 returned empty after 50–66 s | Confirms answer-only code delivery and exposes the write-task judge gap, plus a bench hang that blocked N19 |
| [v1.2.1-rc.4.4](reports/Windows真机复测报告-v1.2.1-rc.4.4.md) | Large exam 1 (20 questions, 54 points): 50.5/54 vs 30.0/54; 319 s vs 856 s; 8 bare-model empty responses; bench 47.1 ms, cold start 214.1 ms | Confirms N23/N19 are fixed and exposes the N29 rule conflict on write-file tasks |
| [v1.2.1-rc.4.5](reports/Windows真机复测报告-v1.2.1-rc.4.5.md) | Large exam 2 (20 questions, 60 points): 48.0/60 vs 45.0/60; 1,653 s vs 1,059 s; judge JSON escaped Windows paths and degraded 3/3; two FA answers truncated at 136 and 390 characters | Separates "avoiding empty responses" from actual answer quality, and exposes N32–N35 |
| [v1.2.1-rc.4.6](reports/Windows真机复测报告-v1.2.1-rc.4.6.md) | math-small 19.5/25 vs 16.5/25; math-large 40.7/56 vs 31.7/56; one FA empty response vs five bare on the large paper; N32–N35 confirmed on real hardware; N36's 9-character evidence rejected by the 10-character floor | First two-paper math comparison; confirms four fixes and exposes N36–N39 |
| [v1.2.1-rc.4.7](reports/Windows真机复测报告-v1.2.1-rc.4.7.md) | math-small 21.5/25 vs 14.5/25; math-large 41.6/56 vs 32.3/56; FA time 126 s / 446 s with `tool.shell` allowed; N37 and N38 confirmed; N36 not measured because a leaked turn kept returning `interrupted`; N40/N41 exposed | Quantifies the shell-allowance gain in score and time; isolates formula-notation and per-step scoring noise |
| [v1.2.1-rc.4.8](reports/Windows真机复测报告-v1.2.1-rc.4.8.md) | Targeted ML02/ML10: N40 3/3, N41 4/4 by content; N42 5/5 clean; N43/N44/N45 exposed; ML10 length span 140–3514 | Confirms formula, step and stale-turn fixes; isolates judge empty evidence, malformed XML tail and self-reversal |
| [v1.2.1-rc.4.9](reports/Windows真机复测报告-v1.2.1-rc.4.9.md) | Tool mini-paper across eight models (6 tasks / 18 points): `qwen3.5:4b` 17/18 (91 s) first, coder and vl 15/18, 9B 14/18, `qwen2.5:7b` 7/18, R1 series and `qwen3:4b` 0/18; 0/8 used `tool.fs.list`; N43 2/2 with no degradation and N44 2/2 kept the body | First multi-model tool-capability comparison; exposes directory-tool discoverability and the missing empty-name circuit breaker |
| [v1.2.1-rc.4.A](reports/Windows真机复测报告-v1.2.1-rc.4.A.md) | Handoff S1–S3 all pass: N47 one `tool.fs.list` call (count=2), N48 two `empty_tool_name` retries then failed, N50 9B reads before answering; S4 small-c 9.5 vs 12.0, 276 s vs 60 s; exposes N51 path wording | Confirms N47/N48/N50 on Windows real hardware; N52 is observation only |
| [v1.2.1-rc.4.B](reports/Windows真机复测报告-v1.2.1-rc.4.B.md) | Checklist 5/5: N51 `root="workspace"`, path="."; N48 two retries then failed; 9B read before reporting missing; bench `platform="windows"` 8/8; N42 5/5; small-a 18.0/20 vs 10.0/20, 120 s vs 346 s; only N53 gate-status wording remains | Confirms rc.4.B has no functional regression; N52 dropped to one follow-up as model variance |
| [v1.2.1-rc.4.C](reports/Windows真机复测报告-v1.2.1-rc.4.C.md) | Executable checks 3/3 passed: version and serve ready both 1.2.1-rc.4.C; N53 `advisory` explained by `reliability=medium` and not counted as a failure; N51/N48/N50/N42 quick regression passed (N42 5/5); S4 8/8 gates, warm 72 ms, write P95 5,927 µs; N54 exposed: missing-file errors still contain the host absolute path | Confirms rc.4.C had no behavioral regression and isolates N54 as a path-contract inconsistency with N51 |
| [v1.2.1-rc.4.D](reports/Windows真机复测报告-v1.2.1-rc.4.D.md) | N54 closed on both branches: missing file reports `workspace/t5-missing.txt 不存在`, path escape reports the fixed `路径越界` text, and the answer no longer repeats a drive letter; N53 `write_gate_status` now degrades to `advisory` under `reliability=medium`; N51/N48/N50/N42 all pass (N42 5/5); small-b 20.0/22 bare vs 20.0/22 FA (273 s vs 141 s); N55 exposed: escape + denied shell can end with an empty answer | Confirms N54 is fixed more thoroughly than expected, and isolates N55 (double denial) plus N56 (documentation of the tool.error/tool.result split) |
| [v1.2.1-rc.4.E](reports/Windows真机复测报告-v1.2.1-rc.4.E.md) | N55's goal confirmed on hardware: 3/3 escape prompts without `tool.shell` produced non-empty answers with `status=ok` (456/148/326 chars); N57 fully blocked — no `escaped` directory at the package root, test root or sibling roots, and a full-disk `pwned.txt` search found nothing; N54/N53/N51/N48/N50/N42 all clean (N42 5/5) | Proves the N55 note-and-hint path works without the kernel fallback, and isolates N57b: the handoff checklist wrongly required `blocked_fallback` on every run, while it only fires when the model still returns nothing |
| [ov1.2.1-IV new-model tool retest](reports/本地模型工具能力复测-ov1.2.1-IV-新增模型.md) | `tool-small` across 11 non-vector models: `qwen3.5:4b` 18/18 (108 s), `qwen2.5-coder:7b` 17/18 (54 s), `qwen3-vl:4b` 17/18 (234 s), `qwen3.5:9b` 17/18 (129 s), `gemma4:e2b` 14/18 (103 s), `qwen2.5:7b` 11/18 (65 s), R1 series and `qwen3:4b` 0/18. New: `gemma4:e2b` chooses all six tools correctly but transcribes T2/T3 answers wrong; `eriktonon/deepseek-v4.1-flash-1017:9b` gets an Ollama tools-parse HTTP 500; `translategemma:4b` is a pure translation model and never calls tools | Extends the same-paper comparison to three new models and separates tool selection from answer correctness |
| [v1.2.1-rc.4.11 local tool retest](reports/本地模型工具能力复测-rc.4.11.md) | `tool-small` across 8 models after `tool.fs.list` was registered: `qwen3.5:4b` 18/18 (108 s), `qwen2.5-coder:7b` 17/18 (54 s), `qwen3-vl:4b` 17/18 (234 s), `qwen3.5:9b` 17/18 (129 s), `qwen2.5:7b` 11/18 (65 s); R1 series and `qwen3:4b` 0/18. All five tool-capable models improved (+1 to +4), none regressed; T3 went from 0–2 to 3/3 for all five | Pins the causal effect of registering `tool.fs.list` (N47): the same paper, same models, only the tool availability changed |
| [v1.2.1-rc.5.1 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.1.md) | N61–N67 all pass: `kb.search` 2/2 `ok` with 3 hits and no kernel poisoning; empty model returns a business error and recovers without restart; `timeout_secs` is declared; array `args` is rejected; `enabled:false` is honored; missing `fs.list` path emits `tool.error`; vector queries 3/3. New N68: disable→enable returned `enabled:true` but the next `kb-stats` failed with `plugin crashed` 3/3 | Confirms the rc.5.1 fixes on Windows hardware and isolates N68 as a plugin-enable lifecycle bug: the enable path must start/health-check the process, not only flip the registry flag |
| [v1.2.1-rc.5.3 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.3.md) | `kb-export` / `kb-import` round-tripped 3 files / 3 chunks / 768 dims without loss; search scores 0.759/0.683/0.779 unchanged. N68 regressed 3/3 (`插件 kb 启动失败: plugin crashed`), N69 left `tool` stuck at `stopped`, N70 saw plugins vanish after about an hour with no log, and N71 exported `app_version:null` with inconsistent `normalization`/`normalized` | Confirms the new backup feature and isolates N68/N69 to plugin spawn; N70/N71 become the rc.5.4 diagnostics and metadata work |
| [v1.2.1-rc.5.2 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.2.md) | N68 passed 3/3 on real hardware: every disable→enable returned `enabled:true` with `plugin.list.live[kb].state=ready`, and `kb-stats` stayed usable. N61/N62/N64/N66/N67 all re-passed; `embeddinggemma-2` cold load finished in about 14 s; vector queries 3/3 with unchanged scores (0.759/0.683/0.779). New N69: on a dirty kernel, `tool.fs.list` kept returning `plugin crashed` until restart, while the clean sequence did not reproduce | Closes N68 on hardware, re-confirms the rc.5.1 fixes, and isolates N69 as a low-priority tool-side crash-retry gap rather than a normal-path failure |
| [v1.2.1-rc.5.4 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.4.md) | N68 3/3 `ready`; N69 recovered `fs.list` and `kb.search` after two external kills; N70 printed `[plugin] … 意外退出` with `last_exit` code/time; N71 wrote `app_version=1.2.1-rc.5.4` and `normalized:true` with no `normalization`. New N72: after three toggles, an export and two kills, `provider-ollama` failed three starts and stayed stopped; clean-kernel repeats did not reproduce | Confirms all four rc.5.4 fixes on hardware and isolates N72 as a dirty-kernel provider restart failure worth host-level serialization and diagnostics |
| [v1.2.1-rc.5.7 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.7.md) | Soak round 1 passed; round 2 failed at the first toggle with `exit.code=5`, `closed_attempts=121`, `child_closed=true`, `total_processes=338`, `total_terminated_processes=0`. Binary-level `closed_attempts>0` proves the N73 close path ran, so handle leak is not the whole root cause. Follow-up bisection excluded named-pipe residue, handle exhaustion, generic HIPS process blocking and spawn rate; a clean `data/` passes both rounds, restoring old `data/` reproduces the failure, and deleting `sessions/` only delays it | Corrects the N72 root-cause direction from process/JOB mechanics to accumulated `data/` state plus repeated spawn, and provides the clean-data reproduction that rc.5.8 must act on |
| [v1.2.1-rc.5.6 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.6.md) | Soak round 1 passed (3/3 toggles, export, two kills, chats recovered; kb returned to ready); round 2 on the same kernel failed at the first toggle before any new kill: `exit.code=5` (`ERROR_ACCESS_DENIED`), empty stderr, 142 ms, `reaped=0`, `total_processes=336`, `total_terminated_processes=0`. N68 3/3, N69, N70 and N71 passed; WebUI self-test RPC passed | Confirms rc.5.6 diagnostics on hardware and isolates N73 (Child handles) and N74 (empty stderr); N72 stays open and becomes the rc.5.7 close/probe/trace work |
| [v1.2.1-rc.5.5 Windows retest](reports/Windows真机复测报告-v1.2.1-rc.5.5.md) | Soak round 1 passed (3/3 toggles, export, two kills, chats recovered); round 2 on the same kernel failed 2/2 before any new kill: `plugin.enable kb` returned `plugin crashed`, then all chats failed. `search` and `review-gate`, never started before, also failed with process count 0. HandleCount 150 excluded a handle leak; restarting the kernel recovered immediately. 3/3 experiment groups repeated "round 1 pass, round 2 fail" | N72 is stable and global-spawn-shaped, not plugin-specific; it remains open and becomes the rc.5.6 host-handle/Job-object investigation |
| [v1.2.1-rc.4.11](reports/Windows真机复测报告-v1.2.1-rc.4.11.md) | Handoff verification: both mock fixtures pass (`N58_BAD_FORMAT` XML error, `N58_MIXED_ERR` `finish=length`), 8/8 real samples `ok` with 4 `tool.error` recoveries, and one Ollama stall misread as a 180 s timeout (`state=idle`, no `chat.finished`) that cleared after restarting Ollama | Confirms N59 on hardware and isolates N60: the idle-plus-no-finish signature belongs to a stuck backend, not the kernel |
| [v1.2.1-rc.4.10H](reports/Windows真机复测报告-v1.2.1-rc.4.10H.md) | N58 real-hardware sampling: 8/8 ok first (no malformed call at all), then 82 runs total — ~14 `tool_format` appearances, 1 failure (1.2%) with no event detail; the full N58 shape in batch 4 #13 (two malformed calls + denied read) ended `ok` with 662 characters. Mock fixture `N58_BAD_FORMAT` proves the 3-step retry chain; N57/N51/N53 clean | Cuts the failure rate an order of magnitude, shows the fallback works when the precondition occurs, and isolates N59: the residual failure cannot be classified without event detail |
| [v1.2.1-rc.4.F](reports/Windows真机复测报告-v1.2.1-rc.4.F.md) | N55 at the corrected bar: 4/5 (598/174/352/442 chars, `status=ok`); run 1 ended `failed` with `finish=tool_calls` and zero text after two `tool_format` retries. N57 blocked with zero files outside the workspace; N54/N53/N51/N48/N50/N42 clean (N42 5/5) | Separates the remaining 20% failure mode — malformed tool calls bypassing the fallback — and isolates N58 |

Thirty-three reports are preserved in their original Chinese wording. Local Windows usernames were replaced before publication. Commands, ports, model names, and event traces are unchanged.

## Exam papers

[`exam-papers/`](exam-papers/) contains eight reusable papers (`small-a`, `small-b`, `small-c`, `large-1`, `large-2`, `math-small`, `math-large`, `tool-small`): 96 questions and 270 points in total. It ships only the paper JSON and a format note, with no runner or historical results. `tool-small` is the six-task / 18-point tool mini-paper used by the rc.4.9 eight-model comparison; it uses `expect_tool` / `check_file` / `answer_any` rather than the generic `checks` schema. Per-paper counts and full scores follow the `full_score` field in each JSON.

## Extracted data

| File | Contents |
|---|---|
| [`data/small-model-comparison.csv`](data/small-model-comparison.csv) | Four task classes from rc.4.1, with scores, latency, and answer lengths |
| [`data/seven-question-exam.csv`](data/seven-question-exam.csv) | Per-question scores and latency from rc.4.2 |
| [`data/review-gate-real-model-runs.csv`](data/review-gate-real-model-runs.csv) | Real-model review-gate milestones from rc.2 through rc.4 |
| [`data/large-2-rc.4.5.csv`](data/large-2-rc.4.5.csv) | Per-question scores, latency and answer lengths for the 20-question large-2 paper (bare vs FeatherAgent) |
| [`data/math-papers-rc.4.6.csv`](data/math-papers-rc.4.6.csv) | Per-question scores for the 28 questions in math-small and math-large (bare vs FeatherAgent) |
| [`data/math-papers-rc.4.7.csv`](data/math-papers-rc.4.7.csv) | Per-question rc.4.7 scores for the same 28 questions, with the shell-allowance run and N37/N38/N40/N41 notes |
| [`data/math-papers-rc.4.8-targeted.csv`](data/math-papers-rc.4.8-targeted.csv) | Targeted rc.4.8 ML02/ML10 rows with status, output length and N44/N45/N46 notes |
| [`data/tool-small-rc.4.9.csv`](data/tool-small-rc.4.9.csv) | Per-task scores, latency and T3 tool choice for the eight-model rc.4.9 tool mini-paper |
| [`data/review-and-xml-rc.4.9-targeted.csv`](data/review-and-xml-rc.4.9-targeted.csv) | Targeted rc.4.9 rows for N43 empty evidence and N44 malformed XML tail |
| [`data/windows-handoff-rc.4.A.csv`](data/windows-handoff-rc.4.A.csv) | Four rc.4.A Windows-handoff rows (S1–S4), including the empty-name breaker and the small-c regression |
| [`data/windows-handoff-rc.4.B.csv`](data/windows-handoff-rc.4.B.csv) | Six rc.4.B Windows-handoff rows: S1–S5, bench and the N42 kill cycle |
| [`data/windows-handoff-rc.4.C.csv`](data/windows-handoff-rc.4.C.csv) | Seven rc.4.C quick-check rows: version, S1–S4, N53, N42 and the N54 absolute-path observation |
| [`data/windows-handoff-rc.4.D.csv`](data/windows-handoff-rc.4.D.csv) | Ten rc.4.D rows: N54 (two branches), N53, N51/N48/N50/N42, small-b, and the N55/N56 findings |
| [`data/windows-handoff-rc.4.E.csv`](data/windows-handoff-rc.4.E.csv) | Twelve rc.4.E rows: version, three N55 runs, N57 write and disk checks, N54/N53, N51/N48/N50/N42, and the N57b checklist finding |
| [`data/windows-handoff-rc.4.F.csv`](data/windows-handoff-rc.4.F.csv) | Fifteen rc.4.F rows: version, five N55 runs, N57 write and disk checks, N54/N53, N51/N48/N50/N42, and the N58 finding |
| [`data/windows-handoff-rc.4.10H.csv`](data/windows-handoff-rc.4.10H.csv) | Fifteen rc.4.10H rows: version, eight N58 samples, the fixture, the 1/82 failure, the recovered full-shape sample, N57/N51/N53 |
| [`data/windows-handoff-rc.4.11.csv`](data/windows-handoff-rc.4.11.csv) | Twelve rc.4.11 rows: version, both fixtures, eight real samples and the Ollama-stall observation |

| [`data/windows-handoff-rc.5.1.csv`](data/windows-handoff-rc.5.1.csv) | Eight rc.5.1 rows: N61–N68 plus the 3/3 vector regression |
| [`data/windows-handoff-rc.5.3.csv`](data/windows-handoff-rc.5.3.csv) | Nine rc.5.3 rows: export/import round-trip, N68/N69/N70/N71, plus N61/N62/N63 and the vector regression |
| [`data/windows-handoff-rc.5.2.csv`](data/windows-handoff-rc.5.2.csv) | Nine rc.5.2 rows: N68, N61–N67, N69 and the 3/3 vector regression |
| [`data/windows-handoff-rc.5.4.csv`](data/windows-handoff-rc.5.4.csv) | Five rc.5.4 rows: N68–N71 confirmations and the new N72 dirty-kernel provider restart failure |
| [`data/windows-handoff-rc.5.5.csv`](data/windows-handoff-rc.5.5.csv) | Eight rc.5.5 rows: round-1 pass, round-2 failure, 3/3 repeatability, global spawn failure, retry trace, exclusions, restart recovery and N72 status |
| [`data/windows-handoff-rc.5.7.csv`](data/windows-handoff-rc.5.7.csv) | Twenty-two rc.5.7 rows: two-round soak, selftest samples, start_failure, five exclusions, clean/old data bisection, equal-length path and tray/idle controls |
| [`data/windows-handoff-rc.5.6.csv`](data/windows-handoff-rc.5.6.csv) | Eight rc.5.6 rows: round-1 pass, round-2 exit-code-5 failure, doctor Job sampling, post-failure selftest, start_failure shape, N68–N71 regression, WebUI RPC and N72/N73/N74 status |
| [`data/tool-small-ov1.2.1-IV-new-models.csv`](data/tool-small-ov1.2.1-IV-new-models.csv) | Eleven-model `tool-small` scores, latency and six task columns for the ov1.2.1-IV new-model retest |
| [`data/tool-small-rc.4.11.csv`](data/tool-small-rc.4.11.csv) | Per-task scores and latency for the eight-model rc.4.11 tool mini-paper, with the T3 tool choice |

## Caveats

- Scores in rc.4.1 and rc.4.2 are rule-based coverage scores, not full correctness grades. The Q1 LRU code was not executed.
- rc.4.2's Q1 result exposed a presentation failure: FA wrote the code with `tool.fs.write` instead of returning a code block. Keyword scoring still counted it as full marks.
- Q6 and Q7 in the bare-model run returned empty responses. FeatherAgent recovered through its empty-response retry path; this is part of the measured difference, not an external correction.
- The review-gate runs are small samples. The 4B model is nondeterministic, so the counts are observations from the recorded runs, not statistically robust estimates.
- Model names and results are historical test records. They are not performance claims about other machines or newer model builds.
- The rc.4.9 tool mini-paper was scored by reading `workspace/default/` directly from the script: tool choice + file state + final answer. It is a rule-based score, not a model's subjective grade. R1 failing each task in about a second is a model/API tool-support fact, not a FeatherAgent parsing failure.
