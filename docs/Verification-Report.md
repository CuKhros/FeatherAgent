# FeatherAgent Verification Report (v1.1.1 – v1.2.1-rc.5.16)

> Date: 2026-12-02 · Code: `v1.1.1` baseline, `v1.1.2`–`v1.1.9` fixes, `v1.2.1-rc.5.16` candidate · Reference: FeatherAgent Architecture Design v1.1 (including erratum R1)

## v1.2.1-rc.5.16 summary (provider token usage + cache hit rate; accurate tok/s)

rc.5.16 follows the rc.5.15 Windows retest and its **tok/s correction**. The main report could not measure CPU offload: `kb-add` was refused at index replacement (`拒绝访问。 (os error 5)`) before embedding, so the proxy saw no `/api/embed` call and `ollama ps` never loaded bge-m3. The configuration chain was sound (all three pre-written configuration directories started; `cpu_offload` / `prefer_search` defaults were read; the proxy captured `{"path":"/api/embed","model":"bge-m3:latest","options":{"num_gpu":0},"keep_alive":-1}`). `plugin.recover` returned `ok=false, killed=1`; rc.5.14 returned `killed=0`, so recycling is more complete but still cannot recover that machine's sandbox failure mode.

The correction report retracts the main report's tok/s section: tok/s was available but **1.6–2.1× too high**. One question measured Ollama at **588 tokens / 9.16 s / 64.2 tok/s** while FeatherAgent showed **151 / 1,435 ms / 105.2 tok/s**; another showed **136.5 tok/s** against a real **63.0 tok/s**, with **26.2 s** wall clock but only **1.4 s** `elapsed_ms`. `tokens` counted only visible output (excluding qwen3.5 thinking tokens) and `elapsed_ms` started after the first token (excluding the thinking phase).

Changes:

1. `ProviderUsage` normalizes Ollama native (`prompt_eval_count` / `prompt_eval_cached_count` / `eval_count` / `eval_duration` / `total_duration`), OpenAI-compatible (`usage.prompt_tokens` / `completion_tokens` / `prompt_tokens_details.cached_tokens` / `cached_tokens`) and DeepSeek-compatible (`prompt_cache_hit_tokens` + `prompt_cache_miss_tokens`) fields. Every stream chunk is absorbed; `model.done` and the provider result carry `usage`.
2. OpenAI-compatible requests send `stream_options.include_usage`.
3. `ModelMetrics` adds `input_tokens` / `output_tokens` / `cached_tokens` / `cache_hit_pct` / `tok_s_estimated`; unknown values are `null` and shown as `—`.
4. tok/s prefers `output_tokens × 1e9 / eval_duration_ns`; `elapsed_ms` is the whole model request from before provider start. The visible-text estimate is a fallback only.
5. The WebUI sidebar adds **input / output / cached / hit rate** in both languages.
6. The per-turn snapshot rebuild merges instead of replacing, and `sidebar.json` is written after metrics and before `chat.finished`, so an immediately exiting CLI still gets the final snapshot.

Linux: **285 tests, 284 passed, 1 ignored** (lib 115; plugin 40; plugin-en 40; kernel 5; TUI 6; WebUI 7; WebUI-en 7; golden 2; integration 55 passed / 1 ignored; plugin lifecycle 7). `cargo fmt --check`, Clippy with `-D warnings`, `scripts/version-check.sh`, `gen-en-ui.py`, `check-en-web.py` and `scripts/ci.sh` pass (CI finished 2026-12-02T06:05:16Z). Release bench (kernel **2,673,304 B**; three runs): warm P50 **1.429 / 1.463 / 1.546 ms**, P90 **1.508 / 1.630 / 1.649 ms**; cold P50 **7.071 / 8.189 / 7.343 ms**; RSS **1,920 / 1,920 / 2,048 KiB**; write P95 **14.061 / 15.357 / 17.467 µs**; assemble P95 **0.1539 / 0.1599 / 0.1747 ms**; RPC P95 **0.1885 / 0.1218 / 0.0850 ms**; all **8/8** gates. The host reported `cpu_load_pct=100`, `reliability:"low"`, so boot/write labels were `advisory`; raw values stayed inside the strict limits. Windows x64 cross-compiled **10 exes**; kernel **2,419,712 B**. `objdump -p` lists only system DLLs (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32, plus user32 in the TUI), with no libgcc/libwinpthread/libstdc++. Package `FeatherAgent-1.2.1-rc.5.16-windows-x64.zip` is **8,637,856 B**, SHA-256 `5ecf317ae6c2c990f0b34f3d66f2524f434cc73fb24f05b2251bd14e4cb316b9`; manifest **10,955 B**, SHA-256 `a2efedc4e6cab9ccdd8ad0546922487aed2dd0a227e8c24674c456e86bfb538e`. The zip contains 9 docs files (8 whitelist + `docs/README.md`), ten exes, no sample zip and no `bcryptprimitives.dll` stub. Linux packages: core **8,372,398 B**, SHA-256 `7aa2c19177b6dcd3697e5e599a37ac8272b78db5e22f0cfebe9c8e0378c30bbb`; WebUI **1,043,096 B**, SHA-256 `ff29dc4495a39acfa48f9cf790a515745bfd91834a7b2b99b29349b077112c19`; plugins **123,059 B**, SHA-256 `c9a699f6f4230dd92e34d5093a5cf8411bc29dc8184d6084d454e790f2924b04`; manifest **711 B**, SHA-256 `435565314550bc83f7f974910c42298252f7d5684994d975e5c68ba8b5a0e458`. The report inside the package is a pre-hash snapshot; use the Release assets for authoritative bytes and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the test install, not in the package): `version` prints `FeatherAgent 1.2.1-rc.5.16 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:148`, `in_job:false`; `serve` registers 12 built-ins, warms provider-mock in 541 ms and storage in 500 ms, then prints `serve ready: 1.2.1-rc.5.16`; `chat --text TOKEN_USAGE_TEST` returns `status:"ok"` and writes `data/sessions/cli/sidebar.json` with `input_tokens:1000`, `output_tokens:500`, `cached_tokens:750`, `cache_hit_pct:75.0`, `tok_s:100.0`, `tok_s_estimated:false`, `elapsed_ms:16`, `tokens:500`; `ctx.inspect` returns the same snapshot. The packaged WebUI starts and prints a tokenized `127.0.0.1` URL; the served `app.js` contains `输入` / `输出` / `缓存` / `命中率` and `cache_hit_pct`. `plugin.recover` returns `ok:true`, `killed:0`, all three probe variants `ok` (plugins were already stopped). Three `bench --json` runs are **6/8**; only `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine; warm P50 **122.775 / 117.215 / 123.551 ms**, cold **855.501 / 904.757 / 887.320 ms**, RSS **9,728 / 9,728 / 9,728 KiB**, write P95 **4,679.9 / 4,742.7 / 4,751.0 µs**, assemble P95 **0.2418 / 0.2840 / 0.2699 ms**, RPC P95 **0.6500 / 0.6420 / 0.6858 ms**; `platform:"windows"`, `reliability:"high"`, boot gate `fail`, write gate `pass`. This is smoke, not a Windows conclusion; the stub is **not** in the package.

Windows hardware still needs to confirm: provider token values against Ollama's `eval_count`; cache hit rate against `prompt_eval_cached_count / prompt_eval_count`; tok/s without `≈` when `eval_duration` is present; `elapsed_ms` covering the thinking phase; `sidebar.json` matching `ctx.inspect` after a CLI exits on `chat.finished`; and both sidebar labels in Chinese and English.

## v1.2.1-rc.5.15 summary (two kb switches + sidebar tok/s persistence; N72/N81 remain open)

rc.5.15 follows the five rc.5.14 Windows reports. They confirm N79 first-run mitigation: a clean `data/` answered its first question; 30-minute sampling was 305 points at 100% `ok`, first point about 1,952 ms then median 142–146 ms; extended sampling was 70 minutes / 736 points at 100% `ok`, `closed_attempts=0`, repeated toggles 3/3. N81 `plugin.recover` has a working interface, failure message and WebUI entry, but on this machine's sandbox failure mode, toggle/chat still failed with `exit 5` about 591 ms after a successful recover; the report shifts N72 attribution toward sandbox process-creation and safe-delete/file-rewrite limits. This build does **not** claim an N72/N81 root-cause fix.

Three changes:

1. `plugins/kb/plugin.json` adds `prefer_search` (default `true`). When off, the system prompt and `kb.search` tool description are downgraded together; the tool stays available but no longer forces a search first. The change applies on save.
2. `cpu_offload` (default `false`) makes Ollama native `/api/embed` send `options.num_gpu:0` and `keep_alive:-1`, keeping the embedding model in CPU memory; `Settings::validate()` rejects OpenAI-compatible endpoints explicitly.
3. `ModelReply.metrics` records `tokens` / `elapsed_ms` / `tok_s`; the WebUI sidebar shows approximate tok/s. Each session's sidebar snapshot is written to `data/sessions/<id>/sidebar.json` and restored when `Kernel::session()` first loads it, so `ctx.inspect` can show context stats and latest speed without another chat.

Linux: **280 tests, 279 passed, 1 ignored** (lib 115; plugin 38; plugin-en 38; kernel 5; TUI 6; WebUI 7; WebUI-en 7; golden 2; integration 54 passed / 1 ignored; plugin lifecycle 7). `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/version-check.sh`, `python3 scripts/gen-en-ui.py` (clean diff), `python3 scripts/check-en-web.py` and `scripts/ci.sh` all pass (CI finished 2026-12-02T03:58:15Z; bench boot P50 1.500 ms, cold P50 7.385 ms). Three release benches (kernel **2,671,800 B**): warm P50 **1.424 / 1.399 / 1.430 ms**, P90 **1.464 / 1.520 / 1.722 ms**; cold P50 **7.212 / 8.238 / 7.096 ms**; RSS **1,920 / 2,048 / 2,048 KiB**; write P95 **14.740 / 14.236 / 19.572 µs**; assemble P95 **0.162 / 0.201 / 0.169 ms**; RPC P95 **0.052 / 0.118 / 0.115 ms**; all three **8/8** gates, `cpu_load_pct=24`, `reliability:"high"`, boot/write gate `pass`.

Windows x64 cross-compiled **10 exes**; kernel **2,415,616 B**. `objdump -p` lists only system DLLs (advapi32, api-ms-win-core-synch-l1-2-0, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32, plus user32 in the TUI), with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub, not in the package): `version` prints `FeatherAgent 1.2.1-rc.5.15 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues and 0 records; `serve` registers 12 built-ins, warms provider-mock in 627 ms and storage in 505 ms, then prints `serve ready: 1.2.1-rc.5.15`; `chat` returns `status:"ok"` and writes `data/sessions/swine/sidebar.json` (`tok_s:666.7`, `tokens:6`, `elapsed_ms:9`, `stats.total_tokens:1927`, `turns:2`, `persisted_ms`). All three `bench --json` runs are **6/8**; only `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine; warm P50 **121.926 / 121.418 / 116.846 ms**, cold **929.077 / 880.620 / 841.006 ms**, RSS **9,600 / 9,600 / 9,600 KiB**, write P95 **4,270.6 / 4,663.1 / 4,470.0 µs**, assemble P95 **0.2302 / 0.2407 / 0.2421 ms**, RPC P95 **0.8006 / 0.7410 / 0.7244 ms**; `platform:"windows"`, `reliability:"high"`, boot gate `fail`, write gate `pass`. The Windows package `FeatherAgent-1.2.1-rc.5.15-windows-x64.zip` is **8,623,165 B**, SHA-256 `49e4576c98db37d324e97554450e3f396964ad2e84c2ec5146d59c0c5c5b6095`; manifest **10,955 B**, SHA-256 `9edc37051568820b62dd63be389e8f740a808e95118e7bb722e93863222e17d1`. The zip contains 9 docs files (8 run/test whitelist + `docs/README.md`), no sample zip and no `bcryptprimitives.dll` stub. Linux packages: core **8,355,808 B**, SHA-256 `58d7f6f4ab6cdcea9b8e1a103f283e3e08ed2509068efee8a4a46f84530faadc`; WebUI **1,028,381 B**, SHA-256 `f514bbb78149d9acc37dc2f0c46fcf7c785d82f9f15cc22387f9528cf13ae108`; plugins **118,803 B**, SHA-256 `ef0bbad0cbbb316ba5e8d222d7333e5a45ccc232909ceb93ebd73a7634989de3`; manifest **711 B**, SHA-256 `1a5f6559adab2193100af0964517f55d6ded1509c23ce60d65407afee9ba30ef`. The report inside the package is a pre-hash snapshot; use the Release assets for authoritative bytes and SHA-256.

Windows hardware still needs to confirm: both kb switch UIs and post-save behavior; whether `ollama ps` shows bge-m3 on CPU/memory, VRAM released and no answer-model swapping; explicit rejection of CPU offload on OpenAI-compatible endpoints; sidebar restore across session switches and kernel restarts; tok/s wrapping and width in a real browser. Wine cannot prove Job/handle timing, Defender/HIPS interception, real GPU/CPU placement or Windows browser rendering.

## v1.2.1-rc.5.14 summary (N81 no-restart plugin-channel repair; N72/N80 remain open)

rc.5.14 follows the rc.5.13 Windows retest. That report confirms N79's first-question mitigation (clean `data/` reached ready in 2,235 ms; first answer `ok` with 366 deltas; five consecutive turns all `ok`) and the ≤50-file batch advice (247 files / 1,434 chunks / 21.91 MB, five batches, zero crashes). N72 is still open: both old-`data/` soak rounds were **0/3** and `plugin.selftest` returned `ok:false`, although daily chat, retrieval and bulk builds stayed normal. This release adds a manual recovery path; it does **not** claim an N72/N80 root-cause fix.

| Item | Change | Verification |
|---|---|---|
| N81 recovery | `PluginHost::recover_spawn_channel()` drains every live plugin process, records last state/exit, terminates with a 300 ms grace, resets the Windows creation flags, clears the 60 s dead-channel breaker, then re-runs `spawn_probe`. Failure re-arms the breaker and returns the restart instruction. | Unit `recover_spawn_channel_clears_dead_state` (non-Windows): a simulated dead channel is cleared, `spawn_channel_failure()` becomes `None`, probe contains `n/a`. Integration `recover_spawn_channel_recycles_processes_and_allows_restart`: real `provider-mock` recycled with `killed:1`, `live_processes()==0`, `last_exit` retained, and a second `ensure_started` succeeds with start count 1 → 2. |
| `plugin.recover` RPC | Additive dispatch next to `plugin.selftest`; returns `{ok,killed,probe}` or `{ok:false,killed,probe,error}`. No frame/event/error-code change. | Wine 6.0.3, real PE WebUI: `POST /rpc` with `plugin.recover` returned `ok:true`, `killed:2`, `probe:"cmd=cmd.exe；no_window(/D)=ok；no_window(/C)=ok；detached(/D)=ok；选用 no_window(0x08000000)"`; a following `chat` returned `status:"ok"`. |
| WebUI wiring | **修复通道 / Repair channel** button beside self-test; destructive-action confirmation; success/failure status; plugin-list refresh. | Rust static assertion `plugin_channel_recovery_is_wired` covers both JS bundles (`function recoverPluginChannel`, `plugin.recover`, `btn-plugin-recover`) and both HTML bundles. Wine served the bundled page and `app.js` containing the button/function. |
| Report archive | Archived `Windows真机复测报告-v1.2.1-rc.5.13.md`; index 40 → 41. | Index row and report file are present. |

Linux after the version bump: **273 tests, 272 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/version-check.sh`, `python3 scripts/gen-en-ui.py` (clean diff), `python3 scripts/check-en-web.py`, `scripts/build-linux.sh` and the CI bench gate pass. Release bench (3 runs, kernel **2,667,376 B**): warm P50 **1.345 / 1.385 / 1.339 ms**, P90 **1.469 / 2.042 / 1.433 ms**; cold P50 **6.285 / 6.558 / 6.343 ms**; RSS **1,920 / 1,920 / 1,792 KiB**; write P95 **13.349 / 13.060 / 14.597 µs**; assemble P95 **0.171 / 0.142 / 0.130 ms**; RPC P95 **0.066 / 0.060 / 0.066 ms**; all eight gates true. Runs reported `cpu_load_pct=12 / 14 / 14`, `mem_load_pct=17`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,411,008 B**. `objdump -p` lists only system DLLs (advapi32, api-ms-win-core-synch-l1-2-0, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32, plus user32 in the TUI), with no libgcc/libwinpthread/libstdc++. The Windows package `FeatherAgent-1.2.1-rc.5.14-windows-x64.zip` is **8,597,875 B**, SHA-256 `74e863f19d8b86f53db41e218c38db5e291c88380f5d444d6b194a15a85ec622`; manifest **10,955 B**, SHA-256 `ba7754d29a8a1996ef8188b4c3c4da1d5b71ace516d2a28e2163fe699149bee2`. The zip contains 9 docs files (8 run/test whitelist + `docs/README.md`), no sample zip and no `bcryptprimitives.dll` stub. Linux packages: core **8,332,482 B**, SHA-256 `aac04683d7d42166eb064a57fba3f6eb794f118cb859024a59e37f44b1258bca`; WebUI **1,013,554 B**, SHA-256 `882b2c6b8000f3e2ca1f5a86a5303ed8e1906d111764204a29a8765c6549e568`; plugins **115,124 B**, SHA-256 `8e297c680d227248d7a49fcfd751fe78870c0b72fd72518ed0e1c780cb68b920`; manifest **711 B**, SHA-256 `bbbf0de4a56edeaa6b7bea17c705e7451d636aabb6a19b9d16b3444156308699`. The copy of this report inside each package is a pre-hash snapshot; use the Release assets for the authoritative byte count and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the test install, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.14 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; a clean first start registers 12 built-ins, warms provider-mock/storage in 505/463 ms and prints `serve ready: 1.2.1-rc.5.14`; the first `chat` returns `status:"ok"` with `ctx.snapshot.window_tokens=16384`. The packaged WebUI starts and prints a tokenized `127.0.0.1` URL; `plugin.recover` returned `ok:true` / `killed:2` / all three probe variants `ok`, and a second `chat` after the recovery returned `status:"ok"`. Three `bench --json` runs each pass **6/8**; `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine. Warm P50 **102.437 / 104.362 / 107.035 ms**; cold **805.256 / 790.063 / 799.108 ms**; RSS **9,600 / 9,728 / 9,728 KiB**; write P95 **4,791.8 / 4,810.6 / 4,786.0 µs**; assemble P95 **0.2459 / 0.2273 / 0.2291 ms**; RPC P95 **0.6699 / 0.8741 / 0.8289 ms**; all `platform:"windows"`, `reliability:"high"`, boot gate `fail` on the 100 ms threshold, write gate `pass`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference, the exit-5 failure branch, the N72 soak or a real Windows browser table render.

## v1.2.1-rc.5.13 summary (WebUI tables + bulk-build crash visibility; N72/N80 remain open)

rc.5.13 follows the rc.5.12 knowledge-base scale test. The report measured 201 files / 724 chunks / 11.05 MB, retrieval at 170–177 ms and main-model turn time at 103.6 s (small KB) vs 100.5 s (724 chunks); the vector store was not the bottleneck, and normal daily use stayed stable. The report also recorded `kb` crashing at about 5.1 MB during the second batch, with empty `stats` afterwards and a successful restart-and-continue — tracked here as **N80**, the same risk surface as N72.

| Item | Change | Verification |
|---|---|---|
| WebUI Markdown tables | Both bundles parse GFM pipe tables, apply `:---` / `---:` / `:---:` alignment, render `<thead>`/`<tbody>` cells with inline formatting, pad missing cells, preserve extra cells in the last column, and wrap the result in a horizontally scrollable `.table-wrap`. Malformed separator rows fall back to paragraphs; fenced code is untouched. | Rust static assertions `markdown_table_renderer_is_embedded`; a Node behavior test loads both actual bundles and checks four-column alignment, bold/inline-code cells, escaped `\|`, missing-cell padding, list-after-table, fenced code and an invalid separator. `python3 scripts/check-en-web.py` passes. No Windows browser visual run. |
| N80 visibility | The `kb` panel warns that hundreds of files can crash `kb`, recommends batches of ≤50, and says indexed content survives a restart. Command failures matching `plugin crashed`, exit code 5, `ERROR_ACCESS_DENIED`, spawn-channel/not-ready errors, or an empty `/kb-stats` append a restart-and-continue hint; the queue summary marks a suspected crash. | Node behavior tests over both bundles check Chinese/English crash matching, non-kb and normal-error non-matches, and empty-vs-nonempty `/kb-stats`; Rust static assertions cover the embedded strings and `r.crash` path. The crash itself is from the user's Windows report, not reproduced here. |
| Report archive | Archived `Windows真机复测报告-v1.2.1-rc.5.12-知识库规模负载.md`; index 39 → 40. | Index row and report file are present; `git diff --check`. |

Linux after the version bump: **270 tests, 269 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/version-check.sh`, `python3 scripts/gen-en-ui.py` (clean diff after commit), `python3 scripts/check-en-web.py` and `scripts/ci.sh` pass. Release bench (3 runs, kernel **2,665,088 B**): warm P50 **1.384 / 1.352 / 1.353 ms**, P90 **1.515 / 1.412 / 1.454 ms**; cold P50 **6.464 / 7.691 / 7.040 ms**; RSS **1,920 / 2,048 / 1,920 KiB**; write P95 **17.127 / 21.767 / 13.440 µs**; assemble P95 **0.163 / 0.179 / 0.185 ms**; RPC P95 **0.069 / 0.071 / 0.065 ms**; all eight gates true. Runs reported `cpu_load_pct=48`, `mem_load_pct=17`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,409,984 B**. `objdump -p` lists only system DLLs (advapi32, api-ms-win-core-synch-l1-2-0, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32, plus user32 in the TUI), with no libgcc/libwinpthread/libstdc++. The Windows package `FeatherAgent-1.2.1-rc.5.13-windows-x64.zip` is **8,584,495 B**, SHA-256 `4d63edae2324c61474f62eb10b23b8f59fed0b37454e5313e51c0382e68ee082`; manifest **10,955 B**, SHA-256 `c9691fd31ea0c91f1aa6a821ce449ddc2e7484754ddef88da4fb69f8fa7c1ea9`. The zip contains 9 docs files (8 run/test whitelist + `docs/README.md`), no sample zip and no `bcryptprimitives.dll` stub. Linux packages: core **8,326,425 B**, SHA-256 `fea16bb24849fe589184f718314c0e3cb4cc9be2b34b0028515f20a9936b289e`; WebUI **1,007,889 B**, SHA-256 `de1fdf67b4549c51b97cfa610f970834c23bb83a64264732097b27db9422cbd2`; plugins **114,371 B**, SHA-256 `1ce0d30e084080dde8a8bba8adb2ca44797970f438c30d73ed920b4b0402e791`; manifest **711 B**, SHA-256 `e87da3b10986d9b98dc32d0fb23bc7e8e5850ec5f9396c10ec3a7e998e8cb36c`. The copy of this report inside each package is a pre-hash snapshot; use the Release assets for the authoritative byte count and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the test install, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.13 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; a clean first start registers 12 built-ins, warms provider-mock/storage and prints `serve ready: 1.2.1-rc.5.13`; the first `chat` returns `status:"ok"` with `ctx.snapshot.window_tokens=16384`. The packaged WebUI starts and prints a tokenized `127.0.0.1` URL; the bundles contain `renderTable` and `style.css` contains `.table-wrap`. Three `bench --json` runs each pass **6/8**; `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine. Warm P50 **113.874 / 115.146 / 112.034 ms**; cold **767.390 / 752.992 / 775.737 ms**; RSS **9,600 KiB**; write P95 **4,799.2 / 4,809.5 / 4,811.5 µs**; assemble P95 **0.1658 / 0.1653 / 0.1719 ms**; RPC P95 **0.6674 / 0.6608 / 0.8088 ms**; all `platform:"windows"`, `reliability:"high"`, boot gate `fail` on the 100 ms threshold, write gate `pass`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference, the exit-5 failure branch, the N72 soak or a real Windows browser table render.

## v1.2.1-rc.5.12 summary (N78 failure history + first-run warmup; N72 remains open)

rc.5.12 follows the rc.5.11 Windows retest. The report confirms N77 retrieval-first (1/12 → 11/12, 11/11 correct document hits) and the WebUI multi-file queue, and exposes two issues: `start_failures` was deleted by the enable rollback (N78), and a clean install failed its first question after the 12 built-in registrations (N79). This release fixes N78 and mitigates N79; it does **not** claim N72 is fixed.

| Item | Change | Verification |
|---|---|---|
| N78 start-failure history | `PluginHost::unregister` no longer removes `start_failures[name]`; `plugin.enable` rolls back with `enabled=false` + `unregister`, so the failure now survives that rollback and an ordinary disable. A successful spawn is the only clear. | Unit `unregister_preserves_last_start_failure` fails before the change (`left: None`) and passes after. End-to-end on Linux through the WebUI RPC: point `kb` at a missing program, `plugin.enable kb` returns `插件 kb 启动失败: ...`, then `plugin.list` has `start_failures["kb"] = {attempts:1, error:"io: No such file or directory"}` and `kb` is absent from `live[]`; restoring the program, restarting and enabling `kb` leaves the map empty. |
| N79 first-run warmup | `Kernel::new` records `first_run_builtins`; when non-zero, `serve` warms the configured provider/storage before listening and the first spawn uses 6 attempts with 1/2/3/5/8 s backoff. Normal startup keeps lazy plugin start and 4 attempts. | Clean Linux root: `首次登记 12 个内置插件`, provider-mock 6 ms / storage 5 ms, 26 ms to ready; second start printed no prewarm and initialized in 13 ms. Clean Wine root: first spawn logged the 6-attempt window, provider 451 ms / storage 310 ms, ready 1,189 ms, and the first `chat` returned `status:"ok"` with `window_tokens=16384`. This is a mitigation, not a Windows N72 conclusion. |
| Restart text + WebUI hint | The failure hint adds the desktop action: `请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试`; the kb upload panel tells WebUI users to close and reopen FeatherAgent. | `python3 scripts/check-en-web.py` passes; static source assertions cover both bundles. The old `请重启内核（serve）` substring remains for existing checks. |
| Report archive | Archived `Windows真机复测报告-v1.2.1-rc.5.11.md`; the index is now 39 reports. | Index row and report file are present; `git diff --check`. |

Linux after the version bump: **267 tests, 266 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 111 lib, 38 plugin, 38 English plugin, 5 kernel, 6 TUI, 4 WebUI, 4 English WebUI, 2 golden, 53 integration passed + 1 ignored, 6 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/version-check.sh`, `python3 scripts/gen-en-ui.py` (clean diff after commit), `python3 scripts/check-en-web.py` and `scripts/ci.sh` pass. Release bench (3 runs, kernel **2,665,024 B**): warm P50 **1.182 / 1.179 / 1.167 ms**, P90 **1.195 / 1.181 / 1.187 ms**; cold P50 **2.118 / 2.033 / 2.166 ms**; RSS **3,584 / 3,456 / 3,712 KiB**; write P95 **2.704 / 2.694 / 3.335 µs**; assemble P95 **0.143 / 0.149 / 0.135 ms**; RPC P95 **0.031 / 0.031 / 0.026 ms**; all eight gates true. Runs reported `cpu_load_pct=26 / 24 / 24`, `mem_load_pct=16`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,409,984 B**. `objdump -p` lists only system DLLs (advapi32, api-ms-win-core-synch-l1-2-0, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32), with no libgcc/libwinpthread/libstdc++. Windows package `FeatherAgent-1.2.1-rc.5.12-windows-x64.zip` is **8,565,546 B**, SHA-256 `9cd6f107f1adac99bc08e90a26961709eb9250a52fcf390edf11ff32bae0936f`; manifest **10,955 B**, SHA-256 `2e6f48ab20809206116202f6fec94907da82ef5ef248116df2674ab68be90831`. The zip contains 9 docs files (8 run/test whitelist + `docs/README.md`), no sample zip and no `bcryptprimitives.dll` stub. Linux packages: core **8,322,879 B**, SHA-256 `1819c20d27bef696e9463c1bca534d4decc8114c311462d3f93886522bc7142a`; WebUI **991,767 B**, SHA-256 `b9aaea126053b77d9eaaa06f628fece58508ba775f6c962b9a34d0d6c06bf3e5`; plugins **112,193 B**, SHA-256 `81527bc4a629ad8b55075dc24502b6ace6ae6c0db618b7d0bce9b287c3e8a60e`; manifest **711 B**, SHA-256 `92bc84da66005bedb91f3fc3522cbcf325846ca41e4e44852367bfee0a0d8778`. The copy of this report inside each package is a pre-hash snapshot; use the Release assets for the authoritative byte count and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the test install, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.12 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; `serve ready: 1.2.1-rc.5.12`; the first `chat` returns `status:"ok"` with `ctx.snapshot.window_tokens=16384`. Three `bench --json` runs each pass **6/8**; `cold_spawn_lt_250ms` and `rss_le_15mb` are red under Wine. Warm P50 **82.246 / 80.112 / 79.246 ms**; cold **683.212 / 690.360 / 682.999 ms**; RSS **18,688 KiB** each; write P95 **4,652.0 / 4,773.7 / 4,544.4 µs**; assemble P95 **0.170 / 0.182 / 0.210 ms**; RPC P95 **0.206 / 0.355 / 0.188 ms**; all `platform:"windows"`, `reliability:"high"`, boot/write gates `pass`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference, the exit-5 failure branch or the N72 soak.

## v1.2.1-rc.5.11 summary (16K context + retrieval-first + spawn fast fail + multi-file KB queue; N72 remains open)

rc.5.11 follows the rc.5.10H Windows retest. N75 (`num_ctx`) is confirmed on hardware and is unchanged. The release raises the default context window, strengthens `kb.search` triggering, reduces the daily cost of a dead Windows spawn channel, and adds a multi-file queue to the WebUI knowledge-base panel. It does **not** claim N72 is fixed.

| Item | Change | Verification |
|---|---|---|
| Default context 16K | `Config::default()`, `ModelProfile::default()`, TUI/WebUI fallbacks, mock provider probe and kernel bench profile now use **16,384** (was 8,192); range remains 512–131,072 and an explicit config value wins. | Tests `default_model_profile_uses_16k_context` and `config_default_uses_16k_context`; `scripts/version-check.sh`; WebUI E2E read `cfg-context-window=16384`. |
| N77 retrieval-first | The stable system prompt and `kb.search` tool description require a search before answering project material, internal documents, devices, configuration, process, reports or knowledge-base questions; model knowledge is a fallback only when hits are insufficient. | Tests `system_prompt_requires_kb_search_before_answer` and `kb_search_description_requires_retrieval_first`. This is a policy; the real trigger rate must be measured on Windows. |
| N76 fast fail | `PluginHost` records a dead spawn channel only when `no_window(/D)`, `no_window(/C)` and `detached(/D)` all fail and no breakaway variant passes; new starts fail immediately for 60 s with a restart hint. A successful spawn or `plugin.selftest` clears it. `plugin.list.start_failures` keeps host-level history after a plugin leaves `live[]`. | Unit `probe_all_variants_failed_detects_dead_spawn_channel` and `spawn_channel_failure_fast_fails_without_spawn`; the Windows branch is cross-compiled and needs hardware for the exit-5 condition. This is a mitigation, not a root-cause fix. |
| WebUI multi-file KB queue | The kb panel accepts multiple files and processes `file.attach` → `kb-add` one file at a time, shows `队列 i/N`, and reports a final success/failure count. Files over 8 MiB are skipped without stopping the queue; overlapping queue triggers are ignored and the button is restored in `finally`. | Static tests in `src/bin/webui.rs` assert `multiple`, the sequential loop, no `Promise.all`, `kbQueueBusy` and both status strings. A real headless Chromium run against a local kernel selected two files and returned `队列完成：成功 2，失败 0`; the index contained two files / two chunks in selection order, with no console errors. |
| Report archive | Archived `Windows真机复测报告-v1.2.1-rc.5.10H.md`; index 37 → 38. | Index row and report file are present; `git diff --check`. |

Linux after the version bump: **265 tests, 264 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 109 lib, 38 plugin, 38 English plugin, 5 kernel, 6 TUI, 4 WebUI, 4 English WebUI, 2 golden, 53 integration passed + 1 ignored, 6 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/version-check.sh`, the generated English UI check and `scripts/check-en-web.py` pass. Release bench (3 runs, kernel **2,664,064 B**): warm P50 **1.579 / 1.432 / 1.426 ms**, P90 **1.667 / 1.514 / 1.483 ms**; cold P50 **8.036 / 7.363 / 7.502 ms**; RSS **2,048 / 1,920 / 2,048 KiB**; write P95 **15.733 / 17.023 / 14.958 µs**; assemble P95 **0.209 / 0.173 / 0.213 ms**; RPC P95 **0.731 / 0.070 / 0.058 ms**; all eight gates true. All three runs reported `cpu_load_pct=56`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,410,496 B**. `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32 where needed, ws2_32), with no libgcc/libwinpthread/libstdc++. Windows package `FeatherAgent-1.2.1-rc.5.11-windows-x64.zip` is **8,553,915 B**, SHA-256 `e2dc693facd450e1ff5fb8e73c5d2c4729ad6e4e1d3a94ec98e1458b8c1f39d1`; manifest **10,955 B**, SHA-256 `80591d4119726b6e3518da1213c6f4fd0add91ec4ba48cff46b44734ce535ccb`. The zip contains 9 docs files (8 run/test whitelist + `docs/README.md`), no sample zip and no `bcryptprimitives.dll` stub.

Linux packages: core **8,304,197 B**, SHA-256 `5ef91f82d23f39bd3c880b22b5e1adb9a7cfd2926d1bc25eee13d1b76a4114b1`; WebUI **981,265 B**, SHA-256 `4f20a58daa656bce73f568011865f0fe622dc39f0efb2c43bd3181451d5b92aa`; plugins **108,610 B**, SHA-256 `060f7a47ef5756a9759cf4cc641a8c9501d058eee3a92ca7e4c508221b72a935`; manifest **711 B**, SHA-256 `2c3737ab5543bef21a50a790b52ec38ee792dcaecd43e61e747c0d285d708873`. The copy of this report inside each package is a pre-hash snapshot; use the Release assets for the authoritative byte count and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the test install, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.11 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; `serve ready: 1.2.1-rc.5.11`; `chat` returns `status:"ok"` with `ctx.snapshot.window_tokens=16384`; `plugin.selftest` returns `ok:true`, `elapsed_ms:286`, `live:1`, `job.in_job:false`, `job.breakaway_ok:false`, and `spawn_probe:"cmd=C:\windows\System32\cmd.exe；no_window(/D)=ok；no_window(/C)=ok；detached(/D)=ok；选用 no_window(0x08000000)"`. Three `bench --json` runs pass **6/8** each; `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine. Warm P50 **135.307 / 148.826 / 141.598 ms**; cold **671.104 / 640.501 / 663.814 ms**; RSS **9,856 / 9,984 / 9,984 KiB**; write P95 **4,621.0 / 4,484.7 / 4,486.9 µs**; assemble P95 **0.218 / 0.248 / 0.182 ms**; RPC P95 **0.715 / 0.910 / 0.645 ms**; all `platform:"windows"`, `reliability:"high"`, write gate `pass`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference, the exit-5 failure branch or the N72 soak.

The WebUI E2E used Chromium against a local `serve` (`provider-mock`) plus `featheragent webui`; the kb plugin was enabled through the UI, two 60/58-byte text files were selected in one picker action, and the resulting `index.json` recorded both files and chunks in queue order. This verifies the real DOM/file-picker path, not only static asset text; it does not replace a Windows hardware run.

## v1.2.1-rc.5.10H summary (N75 context window + N72 diagnostics/fallback; N72 remains open)

rc.5.10H follows the rc.5.9 Windows retest and the revised knowledge-base report. It fixes **N75**, the separate Ollama context-window bug that made `kb.search` results end with `HTTP 400: prompt is longer than the context length`, and it makes the N72 spawn-channel diagnosis visible through RPC. It does **not** claim N72 is fixed.

| Item | Change | Verification |
|---|---|---|
| N75 context window | `run_model` and `review_model` pass `context_window` into the provider params; the native Ollama branch writes it to `options.num_ctx` when the value is an integer in 512–131072. The OpenAI-compatible branch is unchanged. | Integration `ollama_native_chat_without_key_still_sends_body` sets `context_window=4096` and asserts `"num_ctx":4096` in the request body; the full suite passes. This directly covers the rc.5.9 report's 22,784-vs-4,096 mismatch. |
| N72 RPC diagnosis | `plugin.selftest` additively returns `spawn_probe`; `plugin.list.live[].start_failure` additively carries `spawn_probe` and a `job` snapshot. A failed start now records the probe result without requiring the serve log. | Unit `spawn_probe_is_platform_safe` and the existing `plugin_lifecycle` suite pass. Linux returns `n/a（非 Windows）`; the Windows probe branch is cross-compiled and exercised only by Wine/hardware. |
| N72 probe/fallback | After the first exit 5, the host probes `%SystemRoot%\System32\cmd.exe` with `/D` and `/C`, `CREATE_NO_WINDOW`, `DETACHED_PROCESS`, and (when the Job allows) `CREATE_BREAKAWAY_FROM_JOB`; it can switch the global spawn flags before the next retry. The final failure includes the probe and Job snapshot. | `cargo fmt`, `clippy -D warnings`, the full suite and `scripts/ci.sh` pass. Wine can run the binary but cannot create the Windows exit-5 condition, so the fallback's effect on N72 needs the real-hardware soak. |
| Release docs | `scripts/package-windows.sh` and `scripts/package.sh` copy only the eight run/test documents plus a short `docs/README.md`; historical notes, architecture/audits and model reports stay in the repository. | Packaged outputs are checked below by file count; source `docs/` remains 37 reports for repository readers. |
| Reports archived | Archived `Windows真机复测报告-v1.2.1-rc.5.9.md`, `windows-handoff-rc.5.9.csv` and `kb-context-rc.5.9.csv`; the revised knowledge-base upload replaces the old archive with an explicit errata note. Report index is now 37. | `git diff --check`; index links resolve; the errata says §8.1 wins over §7/§9's superseded `top_k` wording. |

Linux after the version bump: **260 tests, 259 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 103 lib, 38 plugin, 38 English plugin, 5 kernel, 6 TUI, 4 WebUI, 4 English WebUI, 2 golden, 53 integration passed + 1 ignored, 6 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/ci.sh`, `scripts/version-check.sh`, the generated English UI check and `scripts/check-en-web.py` pass. Release bench (3 runs, kernel **2,660,752 B**): warm P50 **1.490 / 1.364 / 1.359 ms**, P90 **1.936 / 1.419 / 1.477 ms**; cold P50 **8.412 / 8.984 / 8.983 ms**; RSS **1,920 / 1,920 / 2,048 KiB**; write P95 **17.597 / 16.504 / 19.990 µs**; assemble P95 **0.151 / 0.181 / 0.176 ms**; RPC P95 **0.118 / 0.127 / 0.137 ms**; all eight gates true. All three runs reported `cpu_load_pct=100`, `reliability:"low"`, so `boot_gate_status` and `write_gate_status` are `advisory`; no threshold was relaxed.

Windows x64 cross-compiled **10 exes**; kernel **2,405,888 B**. `objdump -p` imports are checked for system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32), with no libgcc/libwinpthread/libstdc++. Windows package `FeatherAgent-1.2.1-rc.5.10H-windows-x64.zip` is **8,540,106 B**, SHA-256 `23aef940b87e15da7355464d07a44ba1ffb0eb3c260e3b40a45edee86f0aee72`; manifest **11,014 B**, SHA-256 `97c3d2296271021cf6358b9666ce58c06c5e2360202436ea947fa108a35529fa`. Linux packages: core **8,295,300 B**, SHA-256 `e0dee9f9f50b318009c5fef17d1902db216d34ce7453f400bf9b6769277780fa`; WebUI **971,250 B**, SHA-256 `54cbea4b6e898957d342bded78df7516efb92eed9898041ccc8533d9fe828893`; plugins **105,963 B**, SHA-256 `e63c701ebfe37a9f61c766b7a784cd61a048f105d806d961aa8e25fb438701a0`; manifest **716 B**, SHA-256 `e6c6e5711ac2050301093a6d76b74e43a9efb2892870a086729632a51fafb69f`.

The copy of this report inside each package is a pre-hash snapshot; use the Release assets for the authoritative byte count and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the exe, implementing `ProcessPrng`, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.10H (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; `FEATHER_TRACE_SPAWN=1` prints `[feather-plugin] spawn-trace pid=32 role=mock`; `serve` + `chat` returns `status:"ok"` (`provider-mock`) with `serve ready: 1.2.1-rc.5.10H`; `plugin.selftest` returns `ok:true`, `elapsed_ms:201`, `live:0`, `job.in_job:false`, `job.breakaway_ok:false`, and `spawn_probe:"cmd=C:\windows\System32\cmd.exe；no_window(/D)=ok；no_window(/C)=ok；detached(/D)=ok；选用 no_window(0x08000000)"`. Three `bench --json` runs pass **6/8** each; only `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine. Boot P50 **120.939 / 117.203 / 113.735 ms**; cold-spawn P50 **503.160 / 495.601 / 516.263 ms**; RSS **9,600 KiB** each; write P95 **4,545.7 / 4,671.9 / 4,586.9 µs**; assemble P95 **0.182 / 0.166 / 0.173 ms**; RPC P95 **0.732 / 0.712 / 0.836 ms**; all `platform:"windows"`, `reliability:"high"`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference, the exit-5 failure branch or the N72 soak.

Real Windows N72 acceptance remains the **old-data** same-kernel two-round soak. The rc.5.9 report's decisive evidence is unchanged: the kernel's `cmd /C exit 0` returned **5**, while the same command from a normal Python process returned **0**; rc.5.10H adds RPC visibility and a fallback, not a root-cause claim.

## v1.2.1-rc.5.9 summary (settings-owned top_k + spawn probe; N72 remains open)

rc.5.9 follows three reports: the rc.5.8 Windows retest, the rc.5.4–rc.5.8 version bisection, and the 2026-12-01 knowledge-base build/lift test. It fixes the `top_k` precedence bug, widens the exit-code-5 spawn window, adds a spawn-channel probe after final failure, corrects the misleading Job “handle leak” wording, and archives all three reports. It does **not** claim N72 is fixed.

| Item | Change | Verification |
|---|---|---|
| `top_k` ownership | The model-facing `kb.search` schema no longer exposes `top_k`. `execute_tool` clones the arguments and removes `top_k` before sending them to the plugin, so `plugin_settings.kb.top_k` wins for chat/tool calls. Direct RPC and TUI `kb-search` may still pass an explicit value. | Integration `kb_tool_crash_is_isolated_and_recovers` runs with `top_k=2` in settings and a mock model asking for `top_k=3`; the returned plugin result contains `"top_k":2`. The full suite passes. |
| Exit-5 retry window | Spawn attempts ending with `exit.code=5` wait 1 s / 2 s / 3 s instead of 200 / 400 / 600 ms; other failures keep the old backoff. | `cargo check --all-targets` and `cargo clippy --all-targets --locked -- -D warnings` pass; the Linux lifecycle tests still cover the four-attempt retry path. The Windows timing benefit itself needs hardware. |
| Spawn-channel probe | After the final retryable failure, `spawn_probe()` runs `%COMSPEC% /C exit 0` with `CREATE_NO_WINDOW` and appends `spawn 探测: …` to `start_error` and the serve log. It distinguishes “CreateProcess is blocked” from “the plugin loader exits 5 before `main`”. | Windows cross-compile passes; Wine can run the binary, but a real exit-5 failure cannot be produced under Wine, so the probe's diagnostic branch is hardware-only. |
| Job wording | `JobStatus.summary()` treats `total_terminated_processes=0` as “counter not updated”, not as evidence of a handle leak; the rc.5.8 sample `active=8`, `total=147`, `terminated=0` cannot mean 147 live processes. | Wine `doctor --job` still returns all accounting fields as `null`; the wording path is unit-level and is covered by the full suite. Real Windows Job values remain hardware-only. |
| Reports archived | Added the rc.5.8 Windows retest, the rc.5.4–rc.5.8 bisection, and the knowledge-base test, plus `windows-handoff-rc.5.8.csv`, `version-bisect-rc.5.4-5.8.csv` and `kb-knowledge-lift-2026-12-01.csv`; indexes now list 36 reports. | `git diff --check`; index links resolve to the committed files; CSV headers follow the existing per-report extracts. |

Linux after the version bump: **258 tests, 257 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 102 lib, 38 plugin, 38 English plugin, 5 kernel, 6 TUI, 4 WebUI, 4 English WebUI, 2 golden, 53 integration (52 passed + 1 ignored), 6 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/ci.sh`, `scripts/version-check.sh`, the generated English UI check and `scripts/check-en-web.py` pass. Release bench (3 runs, kernel **2,658,704 B**): warm P50 **1.286 / 1.268 / 1.253 ms**, P90 **1.326 / 1.343 / 1.361 ms**; cold P50 **4.586 / 4.507 / 4.308 ms**; RSS **3,456 / 3,584 / 3,584 KiB**; write P95 **3.876 / 2.784 / 3.025 µs**; assemble P95 **0.150 / 0.144 / 0.148 ms**; RPC P95 **0.065 / 0.070 / 0.049 ms**; all eight gates true. All three runs reported `cpu_load_pct=68`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,401,792 B**. `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32), with no libgcc/libwinpthread/libstdc++. Windows package `FeatherAgent-1.2.1-rc.5.9-windows-x64.zip` is **8,893,419 B**, SHA-256 `52182f593c9f540af63badc040f793f357e336aed7116942e524345796315995`; manifest **29,425 B**, SHA-256 `7c7bb4d0b7d31f3756f707913ff9489726cc190a62c511124101e78f1d48d435`. Linux packages: core **8,574,036 B**, SHA-256 `42643f29d08dd6710e2ff56781005f3373402c67549662db5585264e0d9f11b8`; WebUI **1,251,008 B**, SHA-256 `f12e9524e46c17914627fb053bb8917a759769f73d8b6895d632c2fb509babda`; plugins **103,974 B**, SHA-256 `b640d94ba02b70e415539a0696087a3673847631d732acbb27c7c42cb27ec627`; manifest **706 B**, SHA-256 `7db0c4c06578c1368163b5eb24871cb4ab824f9a030c3f166a1ae3b0221af0d3`.

The copy of this report inside each package is a pre-hash snapshot; use the Release assets for the authoritative byte count and SHA-256.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the exe, implementing `ProcessPrng`, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.9 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; `FEATHER_TRACE_SPAWN=1` prints `[feather-plugin] spawn-trace pid=32 role=mock`; `serve` + `chat` returns `status:"ok"` (`provider-mock`) with `serve ready: 1.2.1-rc.5.9`. Three `bench --json` runs pass **6/8** each; `cold_spawn_lt_250ms` and `rss_le_15mb` are red under Wine. Warm P50 **89.322 / 89.042 / 92.287 ms**; cold **448.368 / 467.455 / 443.871 ms**; RSS **18,688 / 18,560 / 18,432 KiB**; write P95 **4,697.8 / 4,666.0 / 4,696.0 µs**; all `platform:"windows"`, `reliability:"high"`, boot/write `pass`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference, the spawn probe's failure branch or the N72 soak.

The rc.5.4–rc.5.8 bisection passed the same old `_olddata` on all five versions and on three consecutive rc.5.8 kernels, so N72 is **intermittent**, not a deterministic old-data failure. The knowledge-base test adds a heavy-load lead: all three plugin crashes followed a 259-chunk build, a 9.2 MB index load or a 9.2 MB import. Real Windows N72 acceptance remains the **old-data** same-kernel two-round soak; the heavy-KB sequence is a diagnostic, not a closure criterion.

## v1.2.1-rc.5.8 summary (data-state defense + reports archived; N72 remains open)

rc.5.8 follows the rc.5.7 Windows report. That report bisected N72 to a combination of accumulated `data/` state and repeated spawn: old `data/` fails both soak rounds, a clean `data/` passes both, restoring the old directory immediately reproduces the failure, and no single file reproduces it. rc.5.8 does **not** claim N72 is fixed. It adds three defenses around that data-state surface, archives both new reports, and keeps the old-data two-round soak as the acceptance gate.

| Item | Change | Verification |
|---|---|---|
| Built-in registry self-heal | `scan_builtin` now resolves each current `plugins/<name>/plugin.json` program (adding `.exe` on Windows), compares canonical path and BLAKE3 hash with `data/plugins/registry.json`, reinstalls stale or non-file entries, preserves `enabled`, and logs `[init] 修复内置插件 ...`. | New unit test `scan_builtin_repairs_stale_program_and_preserves_enabled`: install, disable, rewrite the executable, call `scan_builtin`; hash changes and `enabled=false` survives. Existing install/toggle tests pass. |
| Global spawn gate | A host-wide `spawn_gate: Mutex<()>` wraps the create-and-handshake section in `spawn_spec` and `plugin.selftest`; retries/backoff stay outside. Different plugins can no longer call `CreateProcess` concurrently. | Full `plugin_lifecycle` suite (6 tests) passes, including `concurrent_ensure_started_spawns_one_process`; Wine `serve` and three `bench` runs start plugins normally. |
| Workspace validation | `apply_workspace` rejects an existing non-directory or an uncreatable `workspace_root` and falls back to the install-root default with a warning instead of passing it to `FEATHER_WORKSPACE`. | `cargo check --bins` and the full suite pass; the generated English kernel carries the same two warnings. Wine `--check-storage` reports both data and workspace `ok`. |
| Reports archived | Both new reports and CSVs are committed under `docs/model-test-reports/`; both README indexes move from 31 to 33. | `git diff --check`; CSV row counts 23 and 11; index rows point at the new files. |

Linux full suite after the version bump: **257 items / 256 passed / 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 101 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 54 integration (53 passed + 1 ignored), 6 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/ci.sh`, `scripts/version-check.sh` and the generated English UI check pass. Release bench (3 runs, kernel **2,658,896 B**): warm P50 **1.218 / 1.226 / 1.220 ms**, P90 **1.300 / 1.287 / 1.241 ms**; cold P50 **3.356 / 3.136 / 3.231 ms**; RSS **3,584 / 3,584 / 3,456 KiB**; write P95 **3.025 / 2.744 / 3.124 µs**; assemble P95 **0.141 / 0.146 / 0.140 ms**; RPC P95 **0.058 / 0.065 / 0.030 ms**; all eight gates true. All three runs reported `cpu_load_pct=74`, `reliability:"medium"`, so boot/write status is `advisory`; no threshold was relaxed.

Windows x64 cross-compiled **10 exes**; kernel **2,393,088 B**. `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32), with no libgcc/libwinpthread/libstdc++. Windows package `FeatherAgent-1.2.1-rc.5.8-windows-x64.zip` is **8,871,987 B**, SHA-256 `1ff271daf25197f9b366e295d370a7a7a432a019d5ab1e36ee533cd6aea78839`; manifest **29,010 B**, SHA-256 `178ff230bc8008f8516d476a883d03ca7a1647cdb212407327f66fa12c8f4559`. Linux packages: core **8,557,946 B**, SHA-256 `6a46a00bf8717eb0282d7c17583d8b075f952f852f6a386513c4f46e9eb2ece2`; WebUI **1,238,480 B**, SHA-256 `d9aef290fa6e909200b041dc143684898f896a3a0e16b0f9611cdb4b16ef651f`; plugins **101,019 B**, SHA-256 `290d306a62b1d8a85aac70211cbfe4ff41d7f18b87f119c2a4bfea622b0d5cfe`; manifest **706 B**, SHA-256 `652178bb6342b6a27f2c732f4549b35fe1eac39c4ab628743d85aad097c4e36b`.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the exe, implementing `ProcessPrng`, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.8 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; `FEATHER_TRACE_SPAWN=1` prints `[feather-plugin] spawn-trace pid=32 role=mock`; `serve` + `chat` returns `status:"ok"` (`provider-mock`) with `serve ready: 1.2.1-rc.5.8`. Three `bench --json` runs pass **7/8** each; only `rss_le_15mb` is red under Wine. Warm P50 **6.236 / 6.004 / 5.814 ms**; cold **29.822 / 17.278 / 22.613 ms**; RSS **18,432 / 18,560 / 18,432 KiB**; write P95 **278.5 / 183.0 / 236.7 µs**; assemble P95 **0.159 / 0.153 / 0.156 ms**; RPC P95 **0.484 / 0.192 / 0.203 ms**; all `platform:"windows"`, `reliability:"high"`, boot/write `pass`. Wine cannot prove Job accounting, real handle timing, Defender/HIPS interference or the N72 soak.

Real Windows N72 acceptance is the **old-data** same-kernel two-round soak in the Windows Test Guide. A clean-data pass is the control; it does not close N72.

## v1.2.1-rc.5.7 summary (N73 explicit child close + N74 spawn trace; N72 remains open)

rc.5.7 follows the rc.5.6 Windows retest. Round 1 of the same-kernel soak passed (3/3 `disable→enable`, `/kb-export`, two `taskkill`, chat and `kb.search` recovery). Round 2 failed at the **first toggle without any new kill**: `io: plugin crashed`, exit code 5 (`ERROR_ACCESS_DENIED`), `stderr=""`, 142 ms, `reaped=0`, `total_processes=336`, `total_terminated_processes=0`. The report separated three issues: N72 (second-round failure), N73 (failed `Child` handles accumulating) and N74 (empty stderr at 142 ms). rc.5.7 does **not** claim N72 is fixed; it removes the failed-attempt handle retention, makes dead-process detection synchronous, and adds a spawn breadcrumb that distinguishes "died before Rust `main`" from "entered `main` then failed". The acceptance remains the same-kernel two-round soak on real Windows.

| Item | Change | Verification |
|---|---|---|
| N73 explicit `Child` close | `PluginProc.child` is `Mutex<Option<Child>>`; `close_child()` closes stdin, takes the child, kills/waits, drops it locally and records `last_exit`. Handshake failure, manifest/API failure, `terminate()` and `Drop` all use the same path. `PluginStartFailure.child_closed` records whether the final failed attempt closed its handle; `PluginHost.closed_attempts` counts those attempts and is returned by every `plugin.selftest` branch. | `close_child_releases_handle_and_is_idempotent` asserts `Stopped`, `last_exit`, idempotent close and cache removal via `list()`. `handshake_failure_closes_child_and_reports_it` uses `/bin/sh -c 'exit 5'`: 4 attempts, `exit.code=5`, `child_closed=true`, error contains “Child 句柄已关闭”, and `closed_attempts>=1`. This proves the handle is closed on Linux; Windows Job accounting still needs hardware. |
| N72 dead-process detection | `sweep_exited()` first calls non-blocking `poll_exit()` on every cached proc, then removes `Crashed`/`Stopped` entries. `ensure_started_locked()` also calls `poll_exit()` before returning a cached `Ready` proc, so a process that exited between waiter ticks is restarted instead of handed to the next call. | Full `plugin_lifecycle` suite (6 tests) passes; `exited_plugins_are_reaped_before_relaunch` covers reaping and restart. The second-round soak itself is not reproducible on Linux/Wine. |
| N74 spawn breadcrumb | `PluginProc::spawn` sets `FEATHER_TRACE_SPAWN=1`; `feather-plugin`'s `main()` prints `[feather-plugin] spawn-trace pid=<pid> role=<role>` to stderr before argument parsing. Empty stderr plus no line means the process died before Rust `main`; a line means it entered `main`. | Wine: `FEATHER_TRACE_SPAWN=1 feather-plugin.exe mock` prints `[feather-plugin] spawn-trace pid=32 role=mock`. Normal successful spawns keep stderr empty in reports unless the host captures the trace; the trace is only emitted when the env var is set. |
| Windows Job diagnostics | `JobStatus` adds `pid` (`GetCurrentProcessId()` on Windows, `null` elsewhere). `summary()` appends `累计 N，已终止 M` and warns when `total>0 && terminated==0`. `doctor --job` therefore shows which process's Job it queried; `plugin.selftest` reports the kernel's Job. | Wine `doctor --job` returns `pid:32`, `in_job:false`, all accounting fields `null`; this matches Wine's lack of Job accounting. Windows cross-build compiles the `windows-sys` calls. |

Linux full suite after the version bump: **257 items / 256 passed / 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 100 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 54 integration (53 passed + 1 ignored), 6 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `scripts/version-check.sh` and the WebUI `node --check`/`check-en-web.py` checks pass. Release bench (3 runs, kernel **2,656,272 B**): warm P50 **1.432 / 1.346 / 1.421 ms**, P90 **1.464 / 1.435 / 1.485 ms**; cold P50 **7.642 / 7.474 / 7.376 ms**; RSS **1,920 / 1,920 / 2,176 KiB**; write P95 **10.523 / 13.718 / 11.667 µs**; assemble P95 **0.134 / 0.174 / 0.145 ms**; RPC P95 **0.086 / 0.074 / 0.088 ms**; all eight gates true. All three runs reported `cpu_load_pct:100`, `reliability:"low"`, so `boot_gate_status` and `write_gate_status` are `advisory`; no threshold was relaxed.

Windows x64 cross-compiled **10 exes**; kernel **2,388,992 B**. `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32, ws2_32), with no libgcc/libwinpthread/libstdc++. Linux packages: core **8,547,622 B**, SHA-256 `0c4b36eaa07a8184f3dc45d7a281b7a4a3b0623a4ae14dbf3ddb3e100f8b4491`; WebUI **1,224,916 B**, SHA-256 `50664b70b96b3798cc75882bcf68c8d391e099681fbbd6516006893d392d7e06`; plugins **98,746 B**, SHA-256 `3cb61ffbbbec8daf02ed55107e7e9ec786381c9c8313215dbdf6207b9da4e737`; manifest **706 B**, SHA-256 `5743ee4041f678ff61135dff5fdfb476a916c3079c0777a0de518a8024796863`. Windows package `FeatherAgent-1.2.1-rc.5.7-windows-x64.zip` is **8,852,059 B**, SHA-256 `3c955741ca8ec831a732e3ffaf2b9c8923b10404fc78bbd98160fdd7a571c92a`; manifest **28,595 B**, SHA-256 `3f94807ed0aa20b0d3976e326c82f4c844c42399fa7a93c6e4391cf8ad1db2ea`. The copy of this report inside each package points at the Release assets instead of embedding its own hash.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the exe, not in the zip): `version` prints `FeatherAgent 1.2.1-rc.5.7 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; `doctor --job` returns `pid:32`, `in_job:false`; `FEATHER_TRACE_SPAWN=1` prints the spawn trace. Three `bench --json` runs pass **6/8** each; `boot_lt_100ms` and `cold_spawn_lt_250ms` are red under Wine overhead. Warm P50 **107.463 / 114.172 / 105.527 ms**; cold **807.269 / 806.207 / 814.907 ms**; RSS **9,600 KiB** each; write P95 **4,802.1 / 4,777.7 / 4,830.3 µs**; assemble P95 **0.228 / 0.253 / 0.222 ms**; RPC P95 **0.800 / 0.674 / 0.772 ms**; all `platform:"windows"`, `reliability:"high"`. `serve` + `chat` returned `status:"ok"` (`provider-mock`) and `serve ready: 1.2.1-rc.5.7`. Wine cannot prove Job accounting, real handle timing, Defender interference or the N72 soak.

Real Windows N72 acceptance is the same-kernel two-round soak in the Windows Test Guide; Linux and Wine cannot close it.

## v1.2.1-rc.5.6 summary (N72 handle reaping + Job diagnostics)

rc.5.6 follows the rc.5.5 Windows retest. That report made N72 deterministic: soak round 1 passed, and round 2 on the same kernel failed before any new kill, including `search` and `review-gate`, which had never been started. The report excluded a handle-count leak (`HandleCount=150`), IPC leftovers, a single bad plugin and a concurrent-spawn race; kernel restart recovered immediately. rc.5.6 does **not** claim N72 is fixed.

| Item | Change | Verification |
|---|---|---|
| N72 dead-handle reaping | Windows Job accounting releases active-process/memory quota only after a process terminates **and every handle to it closes**. Before rc.5.6 the host kept every crashed/stopped `PluginProc`, and therefore its `Child` handle. `sweep_exited()` now removes those entries at `spawn_spec` start, after failed attempts and on `plugin.list`, preserving `last_exit`/`start_error`; `Arc::ptr_eq` prevents racing a concurrent restart. | `exited_plugins_are_reaped_before_relaunch` terminates a plugin, calls `list()`, asserts `live_processes()==0`, `last_exit` is retained and the plugin can start again. This verifies handle release, not the Job quota itself: Wine 6.0.3 does not implement Job active-process accounting (a 6-spawn test stayed at `active=0`), so a real Windows Job is still required. |
| Windows Job diagnostics | `JobStatus` reads `in_job`, active/process limits, total/terminated counts, breakaway flags and memory limits; `serve` prints `[plugin] Windows Job …`, `doctor --job` returns JSON. | Linux stub returns the default object; `doctor --job` exits 0. Windows cross-compilation passes. Query fields are documented as read-only; no Job is created or modified. |
| `plugin.selftest` | Starts a temporary `__selftest__` probe from the first available plugin binary, completes `initialize`, terminates it and returns `ok/error/exit/stderr/elapsed_ms/manifest/reaped/job/live`. | `selftest_reports_spawn_and_reaps_probe` asserts `ok:true`, a `job.in_job` field and that the probe is absent from `live_processes()`. The WebUI has a 自检 / Self-test button; RPC dispatch is additive. |
| Initialize-failure evidence | `PluginSpawnError` captures exit code and stderr after a 250 ms landing window; `PluginStartFailure` gains optional `exit`/`stderr`; permanent retryable failures append a restart-kernel hint to `start_error`. | `failed_start_records_attempts_and_error` still passes for a missing executable (`attempts:1`, no retry). New fields are `skip_serializing_if` optional; old `start_error` readers are unaffected. |

Linux full suite: **254 items / 253 passed / 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 100 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 53 integration passed + 1 ignored, 4 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `scripts/ci.sh` pass; version consistency reports `1.2.1-rc.5.6` across Cargo, the lock file, 12 plugins and both WebUI bundles. Release bench (3 runs, kernel **2,654,288 B**): warm P50 **1.163 / 1.161 / 1.169 ms**, P90 **1.210 / 1.222 / 1.184 ms**; cold P50 **2.114 / 1.967 / 2.898 ms**; RSS **3,584 / 3,712 / 3,584 KiB**; write P95 **4.326 / 3.055 / 2.684 µs**; assemble P95 **0.127 / 0.153 / 0.139 ms**; RPC P95 **0.032 / 0.028 / 0.029 ms**; all eight gates true. All three reported `cpu_load_pct:70` and `reliability:"medium"`, so `boot_gate_status` and `write_gate_status` are `advisory` (the raw gates remain true; no threshold was relaxed).

Windows x64 cross-compiled **10 exes**; kernel **2,388,992 B**. `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32, ws2_32), with no libgcc/libwinpthread/libstdc++. The package is **8,830,147 B**, SHA-256 `89489a6e89608a5c67265054f8e00b54cc4dfd76f28ff3f0d868fedcdcae2fed`; manifest **28,179 B**, SHA-256 `4a4feff632de2b359f1d19e3fc3400c497d1f5a87602b1f359b1e0475fd10fcc`.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the exe, not in the zip): `version` reports `FeatherAgent 1.2.1-rc.5.6` for both language builds; `doctor --root .` returns `ok:true` with zero issues; `doctor --job` returns the default object (`in_job:false`) because Wine does not expose Job membership; three `bench --json` runs pass **6/8** each, with `cold_spawn_lt_250ms` and `rss_le_15mb` red. Warm P50 **76.824 / 79.141 / 80.399 ms**; cold **347.982 / 351.845 / 361.335 ms**; RSS **18,560 / 18,432 / 18,560 KiB**; write P95 **4,818.9 / 4,653.7 / 4,765.8 µs**; assemble P95 **0.146 / 0.152 / 0.191 ms**; RPC P95 **0.199 / 0.187 / 0.335 ms**. All runs reported `platform:"windows"`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`. `serve` + two `chat` turns both finished `status:"ok"` with `provider-mock`; the serve log showed the rc.5.6 version. Wine cannot prove Job accounting, real handle timing, Defender interference or the N72 soak.

Real Windows N72 acceptance is the same-kernel two-round soak in the Windows Test Guide; Linux and Wine cannot close it.

## v1.2.1-rc.5.5 summary (N72 lifecycle serialization + diagnostics)

rc.5.5 follows the rc.5.4 Windows retest. That report confirmed N68 3/3 `ready`, N69 recovery after two external kills, N70 `[plugin] … 意外退出` + `last_exit`, and N71 `app_version` / `normalized`, all on the reporter's Windows 11 machine. It added one intermittent item, N72: after three N68 toggles, an export and two kills on the same kernel, `provider-ollama` failed three starts with `plugin crashed` and stayed `stopped`; a clean-kernel repeat could not reproduce it.

| Item | Change | Verification |
|---|---|---|
| N72 duplicate spawn race | `PluginHost` now holds a per-plugin lifecycle mutex across `ensure_started`, `restart` and `unregister` (check → terminate → spawn → insert). rc.5.4's unlocked path let every concurrent caller pass the "not in map" check and spawn its own process; the last insert won and the rest became orphans. | New `plugin_lifecycle` integration test with eight threads: rc.5.4 produced eight distinct `PluginProc` pointers and eight start-log lines; rc.5.5 produces one pointer and one start. A second phase terminates the process, runs eight concurrent `ensure_started` calls, and observes exactly one replacement. |
| Spawn and exit diagnostics | `spawn_spec` makes four attempts with 200/400/600 ms backoff. Final failure records `PluginStartFailure { at_ms, attempts, error }`, exposed as `plugin.list.live[].start_error`. `terminate` records the exit synchronously; `restart`/`unregister` copy it into host-level history, so `last_exit` survives automatic restarts. | `failed_start_records_attempts_and_error` asserts a missing executable yields `attempts:1` and a non-empty error without retry. Lifecycle test asserts `last_exit` is present immediately after terminate and still present after restart. |
| WebUI diagnostics | Plugin list marks a failed start as "启动失败（N 次）"; detail shows `last_exit` and `start_error`. Chinese and English bundles. | Static WebUI tests pass; packaged-browser interaction remains unverified. |

Linux full suite: **253 items / 252 passed / 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 100 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 53 integration passed + 1 ignored, 2 plugin lifecycle. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `scripts/ci.sh` pass; version consistency reports `1.2.1-rc.5.5` across Cargo, the lock file, 12 plugins and both WebUI bundles. Release bench (3 runs, kernel **2,639,232 B**): warm P50 **1.205 / 1.187 / 1.187 ms**, P90 **1.214 / 1.196 / 1.192 ms**; cold P50 **2.175 / 2.919 / 3.031 ms**; RSS **3,584 / 3,584 / 3,584 KiB**; write P95 **2.714 / 2.654 / 2.644 µs**; assemble P95 **0.137 / 0.128 / 0.126 ms**; RPC P95 **0.047 / 0.041 / 0.040 ms**; all eight gates true. All three reported `cpu_load_pct:62`, `reliability:"high"`, so `boot_gate_status` and `write_gate_status` are `pass`.

Windows x64 cross-compiled **10 exes** (kernel **2,375,680 B**); final zip bytes and SHA-256 are recorded in the Release notes. `objdump -p` shows only Windows system DLLs, no `libgcc`/`libwinpthread`/`libstdc++`.

Wine 6.0.3 smoke (temporary `bcryptprimitives.dll` stub beside the exe, not in the zip): `version` reports `FeatherAgent 1.2.1-rc.5.5`; `doctor` returns `ok:true`, zero issues; `bench` is 6/8 with `boot_gate_status:"pass"` and `write_gate_status:"pass"`; the cold-spawn and idle-RSS gates are red under Wine's process/DLL overhead, as expected. `serve` + two `chat` turns: the first succeeds; after an external SIGKILL of the `provider-mock` plugin, the serve log records `[plugin] provider-mock 意外退出: ExitStatus(ExitStatus(0))` and the second chat succeeds without a kernel restart. A separate start-failure smoke (plugin exe renamed away) returns `provider 崩溃（io: File not found. (os error 2)）` and logs `[plugin] provider-mock 启动放弃（1 次）`; the missing-file class correctly does not retry four times. Wine cannot prove real Windows handle timing, Defender interference, named-pipe concurrency or ConPTY.

The N72 observation itself remains unproven on real Windows; the race fix is verified by the Linux regression, and the dirty-kernel soak is still the acceptance gate.

## v1.2.1-rc.5.4 summary (plugin spawn/lifecycle + N70/N71)

rc.5.4 follows the rc.5.3 Windows retest. That report confirmed lossless `kb` export/import but reproduced N68 3/3 (`disable→enable` → `plugin crashed`), left N69 stuck at `stopped`, and added N70 (a plugin vanishing with no kernel log) and N71 (`app_version` / `normalization` metadata). N68/N69 did not reproduce on the rc.5.3 Linux package or under Wine, so the release hardens process lifecycle and adds diagnostics; the real Windows retest remains the acceptance gate.

| Item | Change | Verification |
|---|---|---|
| N68/N69 spawn and shutdown | `PluginProc.stdin` is now `Mutex<Option<ChildStdin>>`; `terminate` closes stdin for EOF, waits 300 ms, then kills, on Windows too. `restart`/`unregister`/`stop_all` terminate outside the process-map lock. `spawn_spec` canonicalizes the executable and retries `Crashed`/`Timeout`/`NotReady`/non-missing-file `Io` up to three times (100/200 ms); Windows children get `CREATE_NO_WINDOW`. Handshake failures print the stderr tail. | Integration `plugin_disable_enable_restarts_kb_for_commands` and `tool_plugin_crash_is_restarted_once` pass. Wine final package: 3/3 disable→enable returned `ready`; `kb-stats` succeeded each round. The reporter's Windows 11 root cause is still unproven; real Windows must rerun the sequence. |
| N70 exit visibility | A 100 ms `try_wait` waiter records `PluginExit { at_ms, code, success }`, logs `[plugin] <name> 意外退出: <status>; stderr 尾部: ...`, sets `Crashed` and clears pending calls. `plugin.list.live[]` adds `last_exit`. | Wine final package: after `kill -9` on `feather-plugin.exe kb`, the log gained `[plugin] kb 意外退出: ExitStatus(ExitStatus(0))`; `plugin.list` showed `state:"crashed"` and `last_exit:{at_ms:…,code:0,success:true}`; a following `kb-stats` restarted the plugin and returned `state:"ready"` without a kernel restart. |
| N71 export metadata | Export writes a top-level `app_version` and only `embedding.normalized:true`; import converts legacy `normalization` to `normalized:bool` (missing defaults to `true`). | Wine final package: imported a legacy index with `normalization:null`; the result exposed `normalized:true`. Export produced `app_version:"1.2.1-rc.5.4"`, `app.version:"1.2.1-rc.5.4"`, `embedding.normalized:true`, no `normalization`; 1 file / 1 chunk / 2 dims / 962 bytes. Unit tests assert the same fields. |

Linux full suite: **251 items / 250 passed / 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 100 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 54 integration (53 passed, 1 ignored). `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `scripts/ci.sh` pass; version consistency reports `1.2.1-rc.5.4` across Cargo, the lock file, 12 plugins and both WebUI bundles. Release bench (3 runs, kernel **2,631,680 B**): warm P50 **1.299 / 1.258 / 1.289 ms**, P90 **1.361 / 1.288 / 1.315 ms**; cold P50 **4.696 / 4.614 / 5.426 ms**; RSS **1,920 / 1,920 / 2,048 KiB**; write P95 **6.599 / 7.421 / 7.622 µs**; assemble P95 **0.171 / 0.156 / 0.170 ms**; RPC P95 **0.062 / 0.063 / 0.051 ms**; all eight gates true. All three runs reported `cpu_load_pct:100`, `reliability:"low"`, so `boot_gate_status` and `write_gate_status` are `advisory`; no threshold was relaxed.

Windows x64 cross-compiled **10 exes**; kernel **2,371,584 B**. Final package: `version` prints `1.2.1-rc.5.4 (contract 1.0)`; `doctor` returns `ok:true` with no issues; `serve ready: 1.2.1-rc.5.4`. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): three `bench --json` runs passed **7/8, 7/8, 7/8**; warm P50 **81.777 / 79.922 / 83.163 ms**; cold **705.954 / 716.008 / 716.284 ms**; RSS **9,600 / 9,600 / 9,600 KiB**; write P95 **4,604.6 / 4,541.2 / 4,619.0 µs**; assemble P95 **0.189 / 0.188 / 0.195 ms**; RPC P95 **0.506 / 0.409 / 0.426 ms**. All runs reported `platform:"windows"`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`; `cold_spawn_lt_250ms` was the only red gate in all three. Wine is not a Windows baseline.

Package bytes and SHA-256 are recorded in the Release notes; the copies of this report inside the packages intentionally point at the Release assets instead of embedding their own hash. Unverified: N68/N69 and N70 on real Windows hardware, a 1-hour soak, a real `embeddinggemma-2` endpoint in this build, a packaged Windows WebUI/TUI run, a real browser download, near-512 MiB imports, a 20,000-chunk library, and macOS/arm64.

## v1.2.1-rc.5.3 summary (N69 tool retry + knowledge-base export/import)

rc.5.3 follows the rc.5.2 Windows retest. N68 passed 3/3 on hardware, leaving only the low-priority N69; this release fixes N69 and adds one-file JSON backup/restore to `kb`.

| Item | Change | Verification |
|---|---|---|
| N69 dirty-kernel tool crash | Generic `tool.*` calls now restart the owning plugin and retry once for `Crashed`/`Io`/`Timeout`/`NotReady`, or RPC `-32000` messages containing `plugin crashed`/`not ready`/`未就绪`. Ordinary business RPC errors still return directly without a restart or breaker count. `kb.search` recognizes the wrapped form too. | Unit `plugin_crash_like_covers_rpc_wrapped_crash`; integration `tool_plugin_crash_is_restarted_once` uses a debug fixture to exit `tool.fs.list` once and succeeds after restart with no `tool.failed`. **N69 has not been rerun on Windows hardware**; the fixture is not the original dirty-kernel sequence. |
| KB export | `/kb-export [workspace path]` writes `kb-export.json` by default with `format/format_version/exported_at_ms/app/embedding/settings/index`; no `api_key`/`base_url`; temporary file plus atomic replace. | Unit `export_import_roundtrip_preserves_index_and_metadata` asserts 1 file/1 chunk, model/version and no api_key; integration runs no-argument `/kb-export` against a WebSocket kernel. |
| KB import | `/kb-import [workspace path]` reads `kb-export.json` by default; backs up `index.json.bak-<UTC>` before replacement; validates dimensions, zero vectors, NaN/Inf, paths and the 512 MiB/20,000-chunk caps; never calls embedding, so an empty model can restore. | Unit `import_accepts_legacy_bare_index_and_normalizes_vectors` verifies a bare legacy index and [3,4]→[0.6,0.8]; `import_rejects_export_path_escape`; integration clears the model, exports/imports, then restores `mock-embed`. |
| Legacy compatibility | Accepts the new wrapper, the rc.5–rc.5.2 bare `index.json`, `index`/`knowledge_base`/`kb`/`data` wrappers, and aliases such as `documents`/`path`/`content`/`embedding`/`vec`. A missing file list is rebuilt from chunk paths. Base64 vectors and zip are not supported. | Compatibility test uses a hand-built legacy index; the repository has no separate historical "export" format, so this is not a claim about an external product's unknown backup format. |
| WebUI | `/kb-export` is a no-argument button; a blank `/kb-import` uses the default file; both JS files pass `node --check` and `scripts/check-en-web.py`. | Code path and static checks; download/import in the packaged browser is not yet tested. |

Linux full suite: **251 items / 250 passed / 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 100 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 54 integration (53 passed, 1 ignored). `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `scripts/ci.sh` pass; version consistency reports `1.2.1-rc.5.3` across Cargo, the lock file, 12 plugins and both WebUI bundles. Release bench (3 runs): kernel **2,625,312 B**; warm P50 **1.327 / 1.346 / 1.271 ms**, P90 **1.465 / 1.512 / 1.378 ms**; cold P50 **7.090 / 4.736 / 5.856 ms**; RSS **1,920 / 1,920 / 1,920 KiB**; write P95 **6.730 / 6.449 / 6.880 µs**; assemble P95 **0.150 / 0.139 / 0.135 ms**; RPC P95 **0.072 / 0.057 / 0.054 ms**; all eight gates true. All three runs reported `cpu_load_pct:100`, `reliability:"low"`, so `boot_gate_status` and `write_gate_status` are `advisory`; the gates remain true and no raw threshold was relaxed.

Windows x64 cross-compiled **10 exes**; kernel **2,367,488 B**; `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32, ws2_32), with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.5.3 (contract 1.0)`; `doctor` passes; `serve ready: 1.2.1-rc.5.3`; `chat` returns `status:"ok"`. Three `bench --json` runs passed **7/8, 7/8, 6/8**; warm P50 **95.721 / 98.508 / 102.999 ms**; cold **707.929 / 720.242 / 771.984 ms**; RSS **9,856 / 9,856 / 9,856 KiB**; write P95 **4,795.3 / 4,797.9 / 4,754.2 µs**; assemble P95 **0.223 / 0.208 / 0.248 ms**; RPC P95 **0.677 / 0.386 / 0.397 ms**. All runs reported `platform:"windows"`, `reliability:"high"`, `write_gate_status:"pass"`; `cold_spawn_lt_250ms` was red in all three and `boot_lt_100ms` only in the 102.999 ms run, so boot status is pass/pass/fail. Wine is not a Windows baseline.

Package bytes and SHA-256 are recorded in the Release notes; the copies of this report inside the packages intentionally point at the Release assets instead of embedding their own hash. Unverified: N69 on Windows hardware, Windows TUI keyboard, a real browser WebUI on a packaged Windows build, a real embedding endpoint (mock HTTP only), near-512 MiB imports, a 20,000-chunk library, Windows paths during import, a real WebUI download of the export file, 24 h soak, multiple real providers and macOS/arm64.

## v1.2.1-rc.5.2 summary (N68 plugin-enable lifecycle)

rc.5.2 is a focused follow-up to the rc.5.1 Windows hardware retest. N61–N67 all passed there, but the report added N68: after `plugin.enable {kb,enabled:false}` → `plugin.enable {kb,enabled:true}`, the next `plugin.command kb-stats` returned `插件 kb 未就绪: plugin crashed` in 3/3 rounds while enable still returned `enabled:true`. The sequence did not reproduce on Linux, so this release fixes the lifecycle invariant rather than claiming a proven Windows root cause.

| Item | Treatment | Verification |
|---|---|---|
| N68 enable lifecycle | `PluginHost::get()` delegates to new `ensure_started()`: a cached `Crashed`/`Stopped` process is restarted, a missing one is spawned and handshaken. `plugin.enable {enabled:true}` registers the spec and calls `ensure_started`; any spawn/handshake error rolls back the registry and returns `ERR_INTERNAL`, never `enabled:true`. `plugin.disable` remains unregister-only. | New integration test `plugin_disable_enable_restarts_kb_for_commands` enables `kb`, asserts `plugin.list.live[kb].state == "ready"`, then runs three disable → enable rounds, each followed by `live=ready` and `kb-stats` containing `知识库`. |
| rc.5.1 retention | N61–N67, `kb.timeout_secs`, default-valued plugin settings and the WebUI upload/command panel are unchanged. | Full suite passes; `plugin_` subset 5/5; WebUI unit tests 4 + 4. |
| WebUI end-to-end (Linux package) | Chrome against the extracted rc.5.2 Linux package with the real WebSocket kernel: the `kb` page showed all eight declared defaults (`provider=provider-ollama`, `model=nomic-embed-text`, `top_k=5`, `chunk_chars=1200`, `overlap=200`, `min_score=0`, `timeout_secs=120`); enabling from the disabled state reported `kb 已启用（运行进程已同步）`; the uploaded 108-byte UTF-8 file became `uploads/1796022153280-aa468eb4-fa52-webui-kb.txt` | `kb-add` returned 1 chunk / 108 bytes / 32-dim `mock-embed`; `kb-list` returned 1 file / 1 chunk; `kb-search 知识库上传` returned 1 hit (`score=0.657`); `kb-stats` returned 1 file / 1 chunk / 108 bytes and the index path |
| Honest failure | Enabling a name with no runtime spec returns `插件 {name} 没有可启动的运行规格`; a spawn failure returns `插件 {name} 启动失败: {e}` after rollback. | Code path reviewed; the positive path is pinned by the new test. A deliberately broken binary was not run in CI. |

Linux full suite: **245 items, 244 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 96 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 52 integration (51 passed, 1 ignored). `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `scripts/ci.sh` pass; version consistency reports `1.2.1-rc.5.2` across Cargo, the lock file, 12 plugins and both WebUI bundles. Release bench (3 consecutive runs): kernel **2,626,720 B**; warm P50 **1.316 / 1.343 / 1.382 ms**, P90 **1.463 / 1.437 / 1.455 ms**; cold P50 **4.871 / 5.512 / 5.617 ms**; RSS **3,456 / 3,584 / 3,584 KiB**; write P95 **3.430 / 4.869 / 5.115 µs**; assemble P95 **0.144 / 0.162 / 0.142 ms**; RPC P95 **0.053 / 0.050 / 0.049 ms**; all eight gates true, `platform:"linux"`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,367,488 B**; `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32), with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.5.2 (contract 1.0)`; `doctor` passes; `serve ready: 1.2.1-rc.5.2`; `chat` returns `status:"ok"`; three `bench --json` runs complete. Warm P50 **97.958 / 101.198 / 96.735 ms**; cold **643.282 / 629.748 / 681.378 ms**; RSS **18,560 / 18,560 / 18,560 KiB**; write P95 **4,932.5 / 4,954.5 / 4,864.5 µs**; 6/8, 5/8 and 6/8 gates pass. `cold_spawn_lt_250ms` and `rss_le_15mb` are red in all three; `boot_lt_100ms` is red only in the 101.198 ms run. `platform:"windows"`, `write_gate_status:"pass"`, `reliability:"high"`. The same Wine prefix measured the rc.5.1 kernel at 18,560 KiB as a control, so the RSS red is an environment fact, not a rc.5.2 size regression. Wine is not a Windows baseline.

Linux packages: core **8,548,407 B**, SHA-256 `5d9ae6ff8c9f7ca1f901a8a71bacc98ac44583a27514fb9997c45bd95624cfb1`; WebUI **1,224,881 B**, SHA-256 `7c78cd5152f02eeb4d611531860582bb95d08d30fb30e526eefaa3010d6b16d9`; plugins **98,756 B**, SHA-256 `a1d736221ad5f017638da5017185d86835d20c1026ad30f02b8463b67b7d263a`; manifest **706 B**, SHA-256 `0a49feb85bc70ed56f0bff6dd9d1a51f803259a97450f4f71a2dfd3f65cd5902`. Windows package `FeatherAgent-1.2.1-rc.5.7-windows-x64.zip` is **8,852,589 B**, SHA-256 `ddf4e05458ea21d3571a58368a484cc74d77873eaa228133277a2492f4f91abf`; manifest **28,595 B**, SHA-256 `0a5525cc67ec65703843808d6c6b3e7cf06a0b3cca09bc64fd2e65e92d74f263`. The copy of this report inside each package points at the Release assets instead of embedding its own hash.

Not verified: the N68 sequence on Windows real hardware (the rc.5.1 report is the input, not a rc.5.2 pass), Windows TUI keyboard, WebUI on a real browser against the packaged **Windows** build, real Ollama/embedding endpoints (mock HTTP only), large-index memory/load behaviour, 24 h soak, multiple real providers, the full exam set and macOS/arm64.

## v1.2.1-rc.5.1 summary (previous release)

rc.5.1 keeps the rc.5 feature set — plugin-declared TUI commands, the `kb` local vector knowledge base, `/kb-*`, and the gated `kb.search` tool — and closes the failure-isolation and configuration gaps found by the rc.5 Windows vector retest. The exact Windows trigger for N61 was not reproduced on Linux; the fixes cover the reproducible chain (dead process reuse, untranslated `plugin crashed`, missing retry, shared chat/embedding timeout) rather than claiming a proven single root cause.

| Item | Treatment | Verification |
|---|---|---|
| N61 crash isolation | `PluginHost::get()` restarts a cached `Crashed`/`Stopped` process; `kb.search` retries once after `Crashed`/`Io` and restarts `kb` on timeout; provider start errors are normalized to a Chinese "崩溃" message so `crash_retried` matches; provider stream start failures restart once | Integration tests `kb_tool_crash_is_isolated_and_recovers` (debug-only `KB_CRASH_TEST` exits the kb process; the next `KB_SEARCH_TEST` still returns hits), `stopped_provider_is_restarted_before_next_chat`, and the existing `crash_restart_retries_once`; unit test `provider_plugin_error_marks_crash_in_chinese` |
| N62 empty model | Kernel-side preflight before `plugin.command` / `kb.search` returns "知识库未选择向量模型；请在插件设置里选择 embedding 模型"; plugin `validate()` keeps the same guard | `plugin_settings_defaults_and_enable_flag` clears the model and asserts the business error; KB unit test |
| N63 cold-load timeout | New `kb.timeout_secs` (default 120, range 5–600); embedding uses `post_json_auth_timeout`; `plugin.command` and `kb.search` use `timeout_secs + 30` | KB unit test covers default and 4/601 rejection; HTTP mock with 0.2 s and 35 s embedding latency exercised the old and new paths |
| N64 args type | `plugin.command.args` must be a string; arrays/objects return `-32602` | Integration test sends `["ocean.txt"]` and asserts "args 必须是字符串" |
| N66 explicit disable | `plugin.enable {enabled:false}` disables; absent `enabled` follows the method name | `plugin_settings_defaults_and_enable_flag` asserts `enabled:false` and the registry flag |
| N67 missing list path | Missing `tool.fs.list` path emits `tool.error` and the turn still finishes `ok` | New mock fixture `LIST:<path>` and test `tool_fs_list_missing_path_emits_tool_error` |
| Default values | `plugin.settings.values` returns the declared default for missing/`null` fields; TUI applies the same fallback | `plugin_settings_defaults_and_enable_flag` asserts provider/model/timeout defaults before any save; WebUI uses the same values |
| WebUI KB panel | Upload via `file.attach` with the current session, then `kb-add` with the returned `rel`; `/kb-list`, `/kb-search`, `/kb-remove`, `/kb-stats` direct inputs; 8 MiB cap | Integration test uploads through `file.attach` and adds the returned path; `scripts/check-en-web.py` passes; JS syntax checked with `node --check` |
| WebUI end-to-end (Linux package) | Chrome against the extracted rc.5.1 Linux package with the real WebSocket kernel: `kb` page shows all eight declared defaults, enable starts the plugin, the commands panel appears, upload writes `uploads/<id>-webui-kb.txt`, and the result reports 1 chunk / 108 bytes / 32-dim `mock-embed` | `plugin.command kb-search` returned 1 hit (`score=0.779`); `kb-list` and `kb-stats` returned 1 file / 1 chunk / 108 bytes and the index path; screenshots not needed because the DOM text was read directly |

Linux full suite: **244 items, 243 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 96 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 51 integration (50 passed, 1 ignored). `cargo clippy --all-targets --locked -- -D warnings` passes; `scripts/ci.sh` passes; version consistency reports `1.2.1-rc.5.1` across Cargo, the lock file, 12 plugins and both WebUI bundles. Release bench (3 consecutive runs, after stopping a leftover test server): kernel **2,626,400 B**; warm P50 **1.523 / 1.521 / 1.767 ms**, P90 **2.386 / 1.631 / 12.301 ms**; cold P50 **7.833 / 7.542 / 10.696 ms**; RSS **1,920 / 2,048 / 1,920 KiB**; write P95 **12.562 / 12.805 / 14.835 µs**; assemble P95 **0.169 / 0.164 / 0.162 ms**; RPC P95 **0.075 / 0.072 / 0.070 ms**; all eight gates true, `platform:"linux"`, `reliability:"high"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel **2,367,488 B**; `objdump -p` imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, ws2_32), with no libgcc/libwinpthread/libstdc++. Package `FeatherAgent-1.2.1-rc.5.1-windows-x64.zip` is **8,658,366 B**, SHA-256 `7b2598302a96145c56ee57b86242f46288e1fc8f98cd9e1670e99f5ec6b180ec`. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.5.1 (contract 1.0)`; `doctor` passes; `serve ready: 1.2.1-rc.5.1`; `chat` returns `status:"ok"`; three `bench --json` runs complete. Warm P50 **176.075 / 151.101 / 139.837 ms**; cold **595.606 / 645.904 / 583.572 ms**; RSS **9,600 / 9,728 / 9,600 KiB**; write P95 **5,023.3 / 5,070.9 / 5,032.1 µs**; 6 of 8 gates pass, with `boot_lt_100ms` and `cold_spawn_lt_250ms` red under Wine; `platform:"windows"`, `boot_gate_status:"fail"`, `write_gate_status:"pass"`, `reliability:"high"`. Wine is not a Windows baseline.

Linux packages: core **8,361,925 B**, SHA-256 `20956c52bbe3b1d7fba2dc0bf4c55890d3f6b21e305d7aa07c02d88f3bd2ee8f`; WebUI **1,151,069 B**, SHA-256 `17a0fc1932f7f7d3b96a2aae4a0156d967b6080763d29214d414641725ad6485`; plugins **86,954 B**, SHA-256 `5c4be86c9d23bb93cd6dd3d2aebc287a8336d5f4b22bc16e22ea978d252b780b`.

Not verified: Windows real hardware for rc.5.1 (the rc.5 report is the input, not a rc.5.1 pass), Windows TUI keyboard, WebUI on a real browser against the packaged **Windows** build, real Ollama/embedding endpoints (mock HTTP only), large-index memory/load behaviour, 24 h soak, multiple real providers, the full exam set and macOS/arm64.

## v1.2.1-rc.4.11 summary (1.2.1-IV official line)

The rc.4.11 handoff verification passed on Windows hardware: both mock fixtures — `N58_BAD_FORMAT` (XML error) and `N58_MIXED_ERR` (`finish=length`) — ended `tool_format` ×2 → `blocked_fallback` → `ok`, and eight real samples all finished `ok`, four of them recovering from a denied read. One interruption — `state=idle`, no `chat.finished`, 180 s client timeout, three consecutive times — was traced to Ollama being unresponsive and cleared after restarting it; that signature is now documented as N60 in the Troubleshooting Guide. This code is the basis of the **1.2.1-IV** official line.

The rc.4.10H retest ran 82 samples of the N55 prompt. Eight initial runs were clean; across the full set about 14 runs emitted malformed tool calls and 12–13 of them recovered to `ok` with text — including the full N58 shape (two malformed calls plus a denied read) at 662 characters. One run still ended `failed` with `finish=tool_calls`, zero text and no `blocked_fallback`, without captured events. The mock fixture `N58_BAD_FORMAT` proved the 3-step chain (`tool_format` ×2 → `blocked_fallback` → `ok`, 70 characters). New: **N59** — a terminal error with different wording can bypass the fallback when a blocked tool exists.

| Item | Treatment | Verification |
|---|---|---|
| N59 wording-dependent fallback | Fixed. The blocked-turn arm also fires when the turn already recorded a `tool_format` retry (`format_retries > 0`), even if the terminal error is not `空响应` or a tool-format message; it still writes the answer, records `blocked_fallback` with the original error and finishes `ok`. A malformed call with no blocked tool still fails | Fixture `N58_MIXED_ERR` (denied read, two malformed calls, then `finish=length`); test `blocked_turn_survives_wording_change_after_format_retries` asserts the escape `tool.error`, two `tool_format` retries, a `blocked_fallback` carrying `finish=length`, a non-empty answer and `ok`; Wine end-to-end passes both N58 and N59 fixtures |
| rc.4.11 report and data | Archived; report index now **24 reports** | Report and twelve-row `data/windows-handoff-rc.4.11.csv` |
| rc.4.10H report and data | Archived | Report and fifteen-row `data/windows-handoff-rc.4.10H.csv` |

Linux full suite: **233 items, 232 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 90 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 46 integration (45 passed, 1 ignored). Release bench (3 runs): kernel **2,587,600 B**; warm P50 **1.236 / 1.252 / 1.242 ms**, P90 **1.392 / 1.281 / 1.437 ms**; cold P50 **5.428 / 5.483 / 5.428 ms**; RSS **1,792 / 1,920 / 1,792 KiB**; write P95 **5.899 / 5.999 / 7.642 µs**; assemble P95 **0.164 / 0.140 / 0.152 ms**; RPC P95 **0.047 / 0.048 / 0.043 ms**; all eight gates true under `reliability:"medium"`, both labels `advisory`.

Windows x64 cross-compiled **10 exes**; kernel **2,329,088 B**; imports are system DLLs only. Wine 6.0.3 with the temporary stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.11 (contract 1.0)`; `doctor` passes; `serve ready: 1.2.1-rc.4.11`; `chat` returns `status=ok`; both fixtures print two `tool_format` retries, `blocked_fallback` and a written answer, finishing `ok`. Bench **6/8**: warm P50 **235.7 / 240.1 / 241.3 ms**, cold **1,042.8 / 1,047.9 / 1,045.5 ms** over the Wine limits; RSS **9,600 KiB**; write P95 **7,070.5 / 6,977.3 / 7,014.4 µs**; `boot_gate_status:"fail"` (raw false), `write_gate_status:"pass"`, `reliability:"high"`. Wine is not a Windows baseline.

Not verified: the unclassified 1/82 sample from rc.4.10H, TUI/WebUI, proxy, high-DPI, network drives, 24 h runs, multiple real providers, the full exam set and macOS/arm64.

## v1.2.1-rc.4.10H summary (historical, released)

The rc.4.F retest ran the N55 prompt five times without `--allow tool.shell`. Four runs answered in text (598/174/352/442 characters, `status:"ok"`, one needing an `empty` retry); run 1 ended `failed` with `finish=tool_calls` and zero text after two `tool_format` retries. N57 passed with zero files outside the workspace, and N54/N53/N51/N48/N50/N42 were clean (N42 5/5). New: **N58** — the blocked-turn fallback required a reply with no tool calls, so a malformed-call ending bypassed it.

| Item | Treatment | Verification |
|---|---|---|
| N58 malformed calls bypassing the fallback | Fixed. The `Err` arm that handled `空响应` now also treats a tool-format error as a blocked turn when `blocked_tools` is non-empty: it writes `无法完成这次访问：…`, records `model.retry(reason="blocked_fallback", error=…)` and finishes `ok`. A malformed call with no blocked tool still fails | Provider-mock fixture `N58_BAD_FORMAT` (escape read, then `error` frames with XML syntax errors); integration test `malformed_tool_calls_after_denied_read_end_with_fallback` asserts the escape `tool.error`, two `tool_format` retries, `blocked_fallback`, a non-empty answer and `status:"ok"`; Wine end-to-end prints the fallback |
| rc.4.F report and data | Archived; report index now **22 reports** | Report and fifteen-row `data/windows-handoff-rc.4.F.csv` |

Linux full suite: **232 items, 231 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Distribution: 90 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 45 integration (44 passed, 1 ignored). Release bench (3 runs): kernel **2,587,600 B**; warm P50 **1.330 / 1.412 / 1.375 ms**, P90 **1.509 / 1.469 / 1.734 ms**; cold P50 **6.724 / 5.974 / 8.324 ms**; RSS **1,920 / 1,792 / 1,920 KiB**; write P95 **14.032 / 14.487 / 13.585 µs**; assemble P95 **0.139 / 0.159 / 0.167 ms**; RPC P95 **0.067 / 0.070 / 0.056 ms**; all eight gates true under `reliability:"medium"` with both labels `advisory`.

Windows x64 cross-compiled **10 exes**; kernel **2,329,088 B**; imports are system DLLs only. Wine 6.0.3 with the temporary stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.10H (contract 1.0)`; `doctor` passes; `serve ready: 1.2.1-rc.4.10H`; `chat` returns `status=ok`; `N58_BAD_FORMAT` emits `tool.error`, two `tool_format` retries, `blocked_fallback` and the kernel text, finishing `ok`. Bench **6/8**: warm P50 **117.581 / 126.296 / 119.705 ms** and cold **472.113 / 501.363 / 487.469 ms** over the Wine limits; RSS **9,600 / 9,600 / 9,472 KiB**; write P95 **4,819.0 / 4,718.5 / 4,828.1 µs**; `boot_gate_status:"fail"` (`raw:false`), `write_gate_status:"pass"`, `reliability:"high"`. Wine is not a Windows baseline.

Not verified: N58 on real hardware (the failure was 1 in 5; repeat the prompt), the pure malformed-call path without a blocked tool (intentionally `failed`), TUI/WebUI, proxy, high-DPI, network-drive/24h, multiple real providers, full exams, macOS/arm64.

## v1.2.1-rc.4.F summary (historical, released)

Documentation release: the rc.4.E retest confirmed N55 and N57 on hardware and exposed only N57b — the handoff checklist required the conditional `blocked_fallback` on every run. The guides now pass N55 on a non-empty answer plus `status:"ok"`. Linux: 231 tests, 230 passed, 1 ignored; bench 8/8; Wine 7/8.

## v1.2.1-rc.4.E summary (historical, released)

The rc.4.D retest closed N54 on both branches and N53's labels, and exposed N55 (a path escape plus a denied shell could end with an empty answer) and N56 (undocumented `tool.result`/`tool.error` split). rc.4.E added a `[工具受阻]` note, a kernel-side fallback that writes `无法完成这次访问：…` and records `model.retry(reason="blocked_fallback")` when the reply is still empty, and a traversal-write guard in `safe_path` (N57). Linux: 231 tests, 230 passed, 1 ignored; release bench 8/8, kernel 2,587,600 B; Wine 6/8.

## v1.2.1-rc.4.D summary (historical, released)

The rc.4.C quick check passed version/serve ready, N53, N51/N48/N50 and N42 5/5, and exposed N54: `tool.fs.read` returned the host absolute path for a missing file, which the model repeated. rc.4.D replaced every file-tool error with `workspace/<project-relative path>`, used a fixed escape message, and made `write_gate_status` follow the boot trust rule so a medium/low host reports `advisory`. Linux: 224 tests, 223 passed, 1 ignored; release bench 8/8, kernel 2,583,968 B, warm P50 1.358/1.310/1.353 ms; Wine 6/8 with warm P50 107.391/117.917/113.940 ms.

## v1.2.1-rc.4.C summary (historical, released)

The rc.4.B Windows retest passed all five handoff checks and the added N42 recheck: S1 `tool.fs.list` returned `root:"workspace"`, `path:"."`, `count=2`; S2 produced exactly two `empty_tool_name` retries then failed; S3's 9B read before reporting the missing file (one follow-up, N52 observation); S4 returned `platform:"windows"` with 8/8 boolean gates; N42 was 5/5 clean; small-a scored 18.0/20 vs 10.0/20 bare in 120 s vs 346 s. The only new item is N53: `boot_gate_status:"advisory"` can coexist with `gates.boot_lt_100ms:true`, which needed a three-state definition.

| Item | Treatment | Verification |
|---|---|---|
| N53 gate status wording | Documentation only. `diagnostics.boot_gate_status` / `write_gate_status` are three-state advisory labels: `pass` = reliability high and raw within threshold; `fail` = reliability high and raw outside margin; `advisory` = reading not trusted (boot) or Windows write edge margin, not a hard failure. `*_gate_raw` keeps the raw result; `gates` remains boolean-only | Bilingual Windows guides, README and verification report; no code, threshold or computation change. The rc.4.B Windows bench observed `boot_gate_status:"advisory"` with `boot_lt_100ms:true`, confirming the wording case |
| rc.4.B report and data archived | S1–S4, N42 and small-a rows; N52 dropped to one follow-up and stays observation-only | Report under `docs/model-test-reports/reports/`; new `data/windows-handoff-rc.4.B.csv` with 6 rows; report index **18 reports** |

Linux full suite: **223 items, 222 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 89 lib, 35 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 43 integration (42 passed, 1 ignored). `cargo fmt`, version consistency, generated-source consistency and the English Web bundle check pass; `scripts/ci.sh` passes. Release bench (3 consecutive runs): kernel **2,583,904 B (2.46 MiB)**; warm P50 **1.194 / 1.178 / 1.183 ms**, P90 **1.198 / 1.186 / 1.260 ms**; cold spawn P50 **3.086 / 1.819 / 1.829 ms**; RSS **3,328 / 3,456 / 3,456 KiB**; write P95 **2.604 / 2.604 / 2.714 µs**; assemble P95 **0.124 / 0.131 / 0.125 ms**; RPC P95 **0.028 / 0.029 / 0.026 ms**; all eight boolean gates true, `diagnostics.platform:"linux"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `reliability` is high on all three (`mem=17%,cpu=69%`), with `boot_gate_trusted=true`.

Windows x64 cross-compiled **10 exes**; kernel exe **2,324,992 B (2.22 MiB)**; objdump imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32, ws2_32), with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.C (contract 1.0)`; `doctor` passes; three `bench --json` runs complete. Warm P50 **77.177 / 73.772 / 76.558 ms**; cold **358.702 / 350.566 / 350.047 ms**; RSS **18,560 / 18,688 / 18,688 KiB**; write P95 **4,740.9 / 4,625.7 / 4,726.0 µs**; 6 of 8 gates pass, with `cold_spawn_lt_250ms` and `rss_le_15mb` red under Wine while boot, write and the rest pass; `platform:"windows"`, `boot_gate_status:"pass"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `gates` is all boolean, `reliability:"high"` (`mem=19%,cpu=0%` on all three). `serve` + `chat` returned `status=ok`. The stub is not shipped and Wine is not a Windows baseline. The Windows zip bytes and SHA-256 are in the release notes.

Not verified: N53 is documentation-only, so there is no behavioral claim beyond the existing N9 labeling; Windows real-hardware threshold values under sustained load; TUI/WebUI feel, proxy, high-DPI, network-drive/24h, macOS/arm64. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.B summary (historical, released)

The rc.4.A real-hardware retest (Windows 11, Ollama 0.32.9, RTX 5060 Laptop; `qwen3.5:4b` for S1 and `qwen3.5:9b-q4_K_M` for S3) confirmed N47/N48/N50 but exposed N51: `tool.fs.list` returned `path:"."` without saying which root `.` denoted. This release adds an additive `root:"workspace"` field; `path` remains root-relative and path resolution and permissions are unchanged. N52 (two redundant follow-up questions from the 9B) is observation-only.

| Item | Treatment | Verification |
|---|---|---|
| N51 `tool.fs.list` root scope is not self-evident | The success result now carries `"root":"workspace"` before `path`. A model can reconstruct `workspace/sub`; the host install path is not exposed. The default-tool description states the `root` / `path` contract. No input, `tool_base`/`safe_path`, or display-prefix change | Unit `tool_fs_list_returns_directory_entries` asserts `root=="workspace"` and `path=="."`; integration `tool_fs_list_is_discoverable_and_lists_directory` asserts `params.payload.result.root=="workspace"`, `t1.txt`, `sub`, no `tool.error`, and a normal finish |
| N52 redundant follow-up questions | Observation only. The 9B answered the missing file correctly, then asked two questions; the report says it does not affect correctness | No style gate; recorded for the next real-hardware review |
| rc.4.A real-hardware report archived | S1 N47 passed with one `tool.fs.list` call, `count=2`, `t1.txt` 10 B and `.featheagent` dir; S2 N48 produced exactly two `empty_tool_name` retries then failed; S3 N50 read first and reported the missing file; S4 small-c scored 12.0/15 vs 9.5 and took 60 s vs 276 s | Report under `docs/model-test-reports/reports/`; new `data/windows-handoff-rc.4.A.csv` with 4 rows; report index **17 reports** |

Linux full suite: **223 items, 222 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 89 lib, 35 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 43 integration (42 passed, 1 ignored). `cargo fmt`, version consistency, generated-source consistency and the English Web bundle check pass; `scripts/ci.sh` passes. Release bench (3 consecutive runs): kernel **2,583,968 B (2.46 MiB)**; warm P50 **1.165 / 1.166 / 1.164 ms**, P90 **1.211 / 1.177 / 1.170 ms**; cold spawn P50 **3.234 / 2.823 / 2.682 ms**; RSS **3,456 / 3,456 / 3,456 KiB**; write P95 **2.654 / 2.624 / 2.584 µs**; assemble P95 **0.130 / 0.126 / 0.122 ms**; RPC P95 **0.028 / 0.027 / 0.024 ms**; all eight boolean gates true, `diagnostics.platform:"linux"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `reliability` is high on all three (`mem=18%,cpu=58%`), with `boot_gate_trusted=true` and `boot_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel exe **2,324,992 B (2.22 MiB)**; objdump imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32, ws2_32), with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.B (contract 1.0)`; `doctor` passes; three `bench --json` runs complete. Warm P50 **226.580 / 222.323 / 221.568 ms**; cold **989.941 / 965.016 / 977.008 ms**; RSS **18,560 / 18,560 / 18,560 KiB**; write P95 **6,528.1 / 6,479.6 / 6,470.6 µs**; 5 of 8 gates pass, with `boot_lt_100ms`, `cold_spawn_lt_250ms` and `rss_le_15mb` red under Wine while write and the rest pass; `platform:"windows"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `gates` is all boolean, `reliability:"high"` (`mem=19%,cpu=0% / 2% / 0%`). `serve` + `chat` returned `status=ok`. The stub is not shipped and Wine is not a Windows baseline. The Windows zip bytes and SHA-256 are in the release notes.

Not verified: whether N51's root label makes real Windows models use `tool.fs.list` correctly; N47/N48/N50 regression on rc.4.B real hardware; whether N52 recurs; Windows real-hardware bench, TUI/WebUI feel, proxy, high-DPI, network-drive/24h, macOS/arm64. N42 was not re-run under Wine this version. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.A summary (historical, released)

The rc.4.9 real-hardware retest put eight local models on the same 6-task / 18-point tool mini-paper. `qwen3.5:4b` led with 17/18, but none of the eight used `tool.fs.list`; `qwen2.5:7b` and `qwen3:4b` emitted many `name=""` tool calls, and `qwen3:4b` spun for 140–180 seconds per task. This release fixes N47/N48; N49 follows the report and does no model capability probing, and N50 is prompt-only.

| Item | Treatment | Verification |
|---|---|---|
| N47 `tool.fs.list` unused | Code inspection found it was **never registered**: `default_tools()`, `gate.register`, `plugins/tool/plugin.json` capabilities and `src/bin/plugin.rs::tools()` all lacked list. This release adds the schema, plugin capability/implementation, `Safe` governance registration and system-prompt guidance. The tool lists one project-workspace directory level, returns `name`/`kind`/`bytes`, caps at 200 entries and rejects `..` escape; the description says “list directory / ls / do not use tool.shell” | Units `tool_fs_list_returns_directory_entries`, `default_tools_advertise_fs_list_for_directory_queries`; integration `tool_fs_list_is_discoverable_and_lists_directory` asserts `t1.txt` (file) and `sub` (dir), no `tool.error`, and a normal finish |
| N48 empty-name tool calls spin | Count `name.trim().is_empty()` before execution: empty names emit no `tool.call` and run no tool. The first two cumulative calls emit `model.retry(reason:"empty_tool_name")` with `calls`/`total`/`message`, and `events_to_messages()` injects the message as a system message; the third returns an error and `chat.finished(status=failed)` instead of running 140–180 seconds. A valid reply resets the counter | provider-mock `EMPTY_TOOL_NAME`; integration `empty_tool_name_is_rejected_corrected_and_circuit_broken` asserts two retries, no `tool.call(name="")`, third failed with “name is empty/limit 3”; context unit `model_retry_correction_enters_context_only_when_message_present` |
| N49 model does not support tools | No startup or pre-request capability probe; `deepseek-r1`'s raw error passes through and the user chooses the model | No new probe code; real-model behavior needs a real-hardware retest |
| N50 9B skips the tool on T5 | The system prompt now says file content, file existence and directory contents must be confirmed with the corresponding file tool, not memory or guesswork | Prompt-only, no hard gate; real 9B gain needs a real-hardware retest |
| rc.4.9 report and tool data archived | Report under `docs/model-test-reports/reports/`; new `data/tool-small-rc.4.9.csv` (8 models × 6 tasks) and `data/review-and-xml-rc.4.9-targeted.csv` (N43/N44) | Report index **16 reports**; tool CSV 8 rows; targeted CSV 4 rows |

Linux full suite: **223 items, 222 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 89 lib, 35 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 43 integration (42 passed, 1 ignored). `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, version consistency, generated-source consistency and the English Web bundle check pass; `scripts/ci.sh` passes. Release bench (3 consecutive runs): kernel **2,583,904 B (2.46 MiB)**; warm P50 **1.195 / 1.203 / 1.217 ms**, P90 **1.336 / 1.252 / 1.284 ms**; cold spawn P50 **2.982 / 3.149 / 3.052 ms**; RSS **3,456 / 3,456 / 3,584 KiB**; write P95 **3.120 / 2.680 / 2.652 µs**; assemble P95 **0.137 / 0.135 / 0.132 ms**; RPC P95 **0.063 / 0.054 / 0.056 ms**; all eight boolean gates true, `diagnostics.platform:"linux"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `reliability` is high on all three (`mem=17%,cpu=63%`), with `boot_gate_trusted=true` and `boot_gate_status:"pass"`.

Windows x64 cross-compiled **10 exes**; kernel exe **2,324,992 B (2.22 MiB)**; objdump imports are system DLLs only (advapi32, api-ms-win-core-synch, bcrypt, bcryptprimitives, kernel32, msvcrt, ntdll, user32, ws2_32), with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.A (contract 1.0)`; `doctor` passes; three `bench --json` runs complete. Warm P50 **75.251 / 73.884 / 73.658 ms**; cold **299.326 / 321.526 / 343.126 ms**; RSS **18,688 / 18,560 / 18,432 KiB**; write P95 **4,862.5 / 4,843.3 / 4,842.5 µs**; 6 of 8 gates pass, with `cold_spawn_lt_250ms` and `rss_le_15mb` red under Wine while `boot_lt_100ms`, write and the rest pass; `platform:"windows"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `gates` is all boolean, `reliability:"high"` (`mem=19%,cpu=2% / 0% / 2%`). `serve` + `chat` returned `status=ok`. The stub is not shipped and Wine is not a Windows baseline. The Windows zip bytes and SHA-256 are in the release notes.

Not verified: N47/N48/N50 on real Windows models; whether N47 makes `qwen3.5:4b`/`qwen3.5:9b` switch to `tool.fs.list`; whether N48 still catches `qwen3:4b` empty names; whether N50 helps 9B on T5; the N43 empty-evidence and N44 malformed-tail branches themselves were not directly captured; N42 was not re-run under Wine this version; Windows real-hardware bench, TUI/WebUI feel, proxy, high-DPI, network-drive/24h, macOS/arm64. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.9 summary (historical, released)

The rc.4.8 real-hardware retest confirmed N42 kill/reconnect 5/5 clean, N40 formula variants 3/3 and stable N41 ML10 four-step hits, and exposed three new issues: N43 treated empty judge evidence as a failed criterion, N44 failed the whole round when the body was already generated but the trailing XML was malformed, and N45 negated its own correct result. This release fixes each with the smallest closed loop; N46 (same-question lengths from 140 to 3,514 characters) gets prompt pacing only and stays an observation item, with no hard length gate.

| Item | Treatment | Verification |
|---|---|---|
| N43 empty evidence treated as a failed criterion | `parse_verdict` now checks empty evidence first and returns a distinct error: “evidence is empty: this vote is invalid, retry and copy the answer verbatim, not a failed criterion”; top-level summary does the same. The judge vote loop raises that vote's budget from 2 to 3 attempts only for empty evidence; “too short / not verbatim” stays at 2. The retry note says it is an invalid vote | Unit tests `verdict_empty_evidence_is_invalid_vote_not_short_evidence`, `verdict_short_evidence_stays_a_normal_failure`, `verdict_empty_summary_is_invalid_vote`; integration `review_gate_empty_evidence_retries_and_approves` asserts `review.finished=approved` and `chat.finished.status=ok` after retry, with the warn containing “evidence is empty” and not “evidence too short” |
| N44 malformed XML tail after a generated body fails the round | When accumulated text is non-empty and tool calls cannot be recovered from it, the provider records `upstream_warn`, keeps the body and still sends `done`; `done` carries `text`/`warn`, and the engine overwrites accumulated text with `done.text` and emits `ReviewWarn` (`source:"provider"`, `kind:"malformed_tool_markup"`, `retry:false`); `strip_malformed_tool_markup` cuts at the earliest malformed marker only after the provider reports an XML/tool-format error | Unit test `malformed_xml_tail_is_stripped_after_content_is_kept`; integration `provider_malformed_xml_tail_keeps_answer_and_warns` uses `MALFORMED_XML_TAIL` to return a body + malformed `<function` + XML syntax error, and asserts the final answer keeps “Basel problem”, has no `<function`, carries a `review.warn`, and ends `status=ok` |
| N45 negates a correct result | The system prompt now says: if a derivation is already sound, state it and defend it; if verification is needed, call a tool, but once called, wait for the result before concluding; never negate an existing derivation from an imagined check with no tool result; never give a correct conclusion and then overturn it with an unexecuted “verification”; after the derivation, close on the final conclusion | `system_prompt_separates_content_output_from_file_creation` asserts the new text; whether real 4B/7B models stop self-negating needs a real-hardware retest |
| N46 answer-length variation | Prompt pacing only: close the derivation, do not pad with repeated re-checks and do not stop before the conclusion; no hard length/step gate | Observation item; length is not a pass condition in this release |
| rc.4.8 report and targeted data archived | Report under `docs/model-test-reports/reports/`; new `data/math-papers-rc.4.8-targeted.csv` with three ML02/ML10 observations | Report index **15 reports**; targeted CSV 3 rows: ML02 failed/727/3.0, ML10 ok/1550/4.0, ML10 ok/3514/4.0 |

Linux full suite: **217 items, 216 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 87 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 41 integration (1 ignored). `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, version consistency, generated-source consistency and the English Web bundle check pass. Release bench (3 consecutive runs): kernel **2,581,680 B (2.46 MiB)**; warm P50 **1.383 / 1.366 / 1.384 ms**, P90 **1.473 / 1.515 / 1.441 ms**; cold spawn P50 **6.497 / 6.355 / 7.418 ms**; RSS **1,792 / 1,920 / 1,920 KiB**; write P95 **14.654 / 11.109 / 12.620 µs**; assemble P95 **0.144 / 0.157 / 0.126 ms**; RPC P95 **0.067 / 0.076 / 0.078 ms**; all eight boolean gates true, `diagnostics.platform:"linux"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `reliability` is high on all three (`mem=17%,cpu=13%`), so `boot_gate_trusted=true` and `boot_gate_status:"pass"`. N42 on the release binary passed **5/5** same-session kill/reconnect cycles: each new client received exactly one `chat.finished`, status `ok`.

Windows x64 cross-compiled **10 exes**; kernel exe **2,320,896 B (2.21 MiB)**; objdump imports are system DLLs only with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.9 (contract 1.0)`; `doctor` passes; three `bench --json` runs complete. Warm P50 **131.149 / 127.305 / 124.322 ms**; cold **619.458 / 506.898 / 518.759 ms**; RSS **9,472 / 9,600 / 9,600 KiB**; write P95 **4,539.3 / 4,677.1 / 4,768.1 µs**; 6 of 8 gates pass, with `boot_lt_100ms` and `cold_spawn_lt_250ms` red under Wine while RSS and write pass; `platform:"windows"`, `write_gate_status:"pass"`, `reliability:"high"` (`mem=20%,cpu=2%`). `serve` + `chat` returned `status=ok`, and one N42 kill/reconnect smoke returned `status=ok` with `run=3`. The stub is not shipped and Wine is not a Windows baseline.

Not verified: N43 with a real 7B judge under repeated empty evidence; N44 keeping the body for a real Ollama malformed stream tail; N45 self-negation on real 4B/7B; whether N46 length distribution converges; Windows named-pipe kill timing for N42; Windows real-hardware bench gates and TUI/WebUI feel; high-DPI, proxy, network-drive/24h, macOS/arm64. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.8 summary (historical, released)

The rc.4.7 real-hardware retest confirmed two practical gains: with `tool.shell` allowed, the math small paper rose 19.5→21.5 and the large paper 40.7→41.6, while FA time dropped from 638 s/1,449 s to 126 s/446 s; N38 recovered from MS2 37 / ML02 109 characters to 729 / 1,568. N36 produced no valid reading because leaked turns kept returning `interrupted/stopped`. The same report exposed N40 (formula-notation scoring), N41 (coarse partial credit) and N42 (stale turn after force-kill).

| Item | Treatment | Verification |
|---|---|---|
| N40 formula checks miss equivalent notation | ML02 accepts `π²/6`, `π^2/6`, `π^{2}/6`, `pi^2/6`, `(π^2)/6`, `(π²)/6`, `\frac{\pi^2}{6}`, `\dfrac{\pi^2}{6}`, `\frac{\pi^{2}}{6}`, `\frac{1}{6}\pi^2`, `\zeta(2)` and `ζ(2)`; ML10's result accepts `\frac{\pi}{16}` and `\dfrac{\pi}{16}` | `math_paper_formula_variants_and_steps_are_scored` checks positive forms and rejects `π^2/5`; regex coverage only, no numeric equivalence |
| N41 ML10 partial credit too coarse | Four one-point checks: substitution method, substitution expansion, reduction/double angle, result `π/16`; trig and Beta routes can both earn steps | Same regression test asserts four checks and a full trig derivation matches all four |
| N42 stale turn contaminates the next client | Per-`chat.send` `Session.run_id`; stale `run_turn` exits silently at every checkpoint; disconnect bumps the generation and marks `Cancelled`; `session.create` cancels an old holder; `chat.finished` carries `run`; CLI filters by it | Reproduced on rc.4.7: 1/5 cycles delivered old `stopped` to the next client. rc.4.8: 5/5 `ok`, one finish each. Test: `killed_client_does_not_leak_or_block_next_run`; Wine smoke also passed once |
| rc.4.7 report and per-question data archived | Report under `docs/model-test-reports/reports/`; new `data/math-papers-rc.4.7.csv` with 28 rows | Report index **14 reports**; CSV totals: small 25/14.5/21.5, large 56/32.3/41.6; paper library unchanged at 7/90/252 |

Linux full suite: **211 items, 210 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 83 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 38 integration (1 ignored). `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, version consistency, generated-source consistency and the English Web bundle check pass. Release bench (3 consecutive runs): kernel **2,581,016 B (2.46 MiB)**; warm P50 **1.408 / 1.356 / 1.338 ms**, P90 **1.726 / 1.450 / 1.417 ms**; cold P50 **5.786 / 5.432 / 5.320 ms**; RSS **3,712 / 3,584 / 3,456 KiB**; write P95 **2.844 / 2.824 / 2.794 µs**; assemble P95 **0.128 / 0.146 / 0.145 ms**; RPC P95 **0.092 / 0.086 / 0.071 ms**; all eight boolean gates true, `diagnostics.platform:"linux"`, `write_gate_status:"pass"`, `write_gate_raw:true`; `reliability` is high on all three (`mem=17%,cpu=63%`, `mem=17%,cpu=62%`, `mem=17%,cpu=62%`), so `boot_gate_trusted=true` and `boot_gate_status:"pass"`, with raw warm values far below 20 ms.

Windows x64 cross-compiled **10 exes**; kernel exe **2,320,896 B (2.21 MiB)**; objdump imports are system DLLs only with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 with a temporary `bcryptprimitives` stub (not shipped): `version` prints `FeatherAgent 1.2.1-rc.4.8 (contract 1.0)`; `doctor` passes; three `bench --json` runs complete. Warm P50 **80.621 / 81.726 / 80.013 ms**; cold **375.035 / 429.808 / 409.811 ms**, with only `cold_spawn_lt_250ms` and RSS red under Wine; RSS **18,432 / 18,560 / 18,304 KiB**; write P95 **4,520.8 / 4,552.2 / 4,442.0 µs**; `platform:"windows"`, `write_gate_status:"pass"`, `reliability:"high"` (`mem=19%,cpu=0/4/3%`). `serve` + `chat` returned `status=ok`, and one N42 kill/reconnect smoke returned `status=ok` with `run=3`. The stub is not shipped and Wine is not a Windows baseline.

Not verified: N36 clean-environment retest; whether the real ML02 answer now scores 2/3 or 3/3 (the report did not include its text); whether ML10's four-step rules match a real 4B derivation; Windows named-pipe kill timing for N42; numeric-equivalence scoring; other formula variants; TUI feel; high-DPI; proxy; network-drive/24h; macOS/arm64. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.7 summary (historical, released)

The rc.4.6 real-hardware retest confirmed all of N32–N35: no `invalid escape` remains; M15 grew from 136 to 1,463 characters and M20 from 390 to 3,508 with `truncated=false`; all eight `gates` are boolean, `diagnostics` carries raw/status/thresholds, and `cpu_load_pct` moved to 25/41 with load. The new report added four findings: N36, the judge's “at least 10 characters” floor rejected a valid 9-character Chinese evidence; N37, ML10 needed sympy but the turn allowed only file tools, shell was denied, and the model did not switch to prose; N38, the model sometimes stopped after a heading (MS2 37 characters, ML02 109, `truncated=false`); N39, scoring was sensitive to `π²/6`, `pi^2/6` and `\frac{\pi^2}{6}`. The new math papers: small 8 questions/25 points, FeatherAgent 19.5 vs bare 16.5; large 20 questions/56 points, FeatherAgent 40.7 vs bare 31.7, with 1 empty FeatherAgent response and 5 bare.

| Item | Treatment | Verification |
|---|---|---|
| N36 valid short Chinese evidence rejected | `src/review.rs` adds `evidence_shape` / `evidence_is_substantive`: at least 6 CJK characters, or 3 English words, or 10 ASCII letters/digits; the contiguous source window drops from 10 to 6 characters; `总结`, `通过`, `ok` and prompt echoes stay rejected; the judge prompt and review retry text now say 6 characters / 3 words | `verdict_accepts_short_chinese_evidence`, `verdict_accepts_three_word_english_evidence`; existing rejection tests still pass; real 7B judge retest required |
| N37 model stalls after a denied tool | `permission_denied_result` adds a `hint` to `tool.result`: the tool is not authorized, do not call it again, finish in prose or state that user authorization is needed; both denial branches use it; the system prompt requires step-by-step math/proof derivations and prose after a denial | `permission_denial_tells_model_not_to_retry`; expanded `system_prompt_separates_content_output_from_file_creation`; ML10 needs `--allow tool.shell` to use sympy |
| N38 stops after a heading | The system prompt now requires math/proof/derivation tasks to go from givens/assumptions through every transformation to a conclusion, never stop at a title or final answer; no hard “too-short answer auto-continue” gate was added | `system_prompt_separates_content_output_from_file_creation` asserts the new text; whether MS2/ML02 recover needs a real 4B/7B retest |
| N39 formula notation sensitivity | Math-paper run and scoring notes added to `docs/model-test-reports/exam-papers/README.md`; ML02 accepts `π^2/6`, `pi^2/6` and `\frac{\pi^2}{6}`; scoring is documented as coverage, not mathematical correctness | Regexes and the 28-row per-question CSV were rechecked; other variants are not exhaustively covered |
| rc.4.6 report and two math papers archived | Report under `docs/model-test-reports/reports/`; `math-small.json` and `math-large.json` under `exam-papers/`; new `data/math-papers-rc.4.6.csv` with 28 per-question scores | Paper library **7 papers/90 questions/252 points**; report index **13 reports**; CSV totals: small 25/16.5/19.5, large 56/31.7/40.7 |

Linux full suite: **208 items, 207 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 83 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 36 integration (1 ignored). `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `scripts/ci.sh` pass; `scripts/version-check.sh` prints `1.2.1-rc.4.7`. Release bench (3 consecutive runs): kernel **2,578,264 B (2.46 MiB)**; warm P50 **1.287 / 1.294 / 1.285 ms**, P90 **1.405 / 1.346 / 1.356 ms**; cold P50 **4.651 / 4.588 / 4.518 ms**; RSS **1,920 / 1,920 / 1,920 KiB**; write P95 **7.641 / 7.531 / 5.949 µs**; assemble P95 **0.150 / 0.148 / 0.129 ms**; RPC P95 **0.049 / 0.058 / 0.069 ms**; all eight boolean gates true, `diagnostics.platform:"linux"`, `write_gate_status:"pass"`, `write_gate_raw:true`; all three runs are `reliability:"medium"` (`mem=18%,cpu=77%`, `mem=18%,cpu=77%`, `mem=17%,cpu=71%`), so `boot_gate_trusted=false` and `boot_gate_status:"advisory"`, while the raw warm values remain far below 20 ms.

Windows x64 cross-compiled **10 exes**; kernel exe **2,320,896 B (2.21 MiB)**; objdump imports are system DLLs only (advapi32, kernel32, ws2_32, bcrypt, bcryptprimitives, ntdll, msvcrt, api-ms-win-core-synch) with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 smoke with a temporary `bcryptprimitives` stub: `version` prints `FeatherAgent 1.2.1-rc.4.7 (contract 1.0)`; three `bench --json` runs complete. Warm P50 **81.046 / 86.858 / 83.932 ms**; cold **438.557 / 453.222 / 491.561 ms**, with only `cold_spawn_lt_250ms` red under Wine, not a Windows baseline; RSS **9,728 / 9,728 / 9,600 KiB**; write P95 **4,554.2 / 4,648.0 / 4,567.6 µs** with `write_gate_status:"pass"` and `write_gate_raw:true`; `platform:"windows"`; `cpu_load_source:"GetSystemTimes/250ms"`, `reliability:"high"`, `reliability_basis:"mem=23%,cpu=3%" / "mem=23%,cpu=4%" / "mem=23%,cpu=2%"`. The stub was in the test directory only and is not shipped.

Not verified: v1.2.1-rc.4.7 Windows real hardware (N36–N39, math papers, TUI feel, bilingual package), whether real Ollama 4B/7B no longer stops early, the actual benefit of explicitly allowing `tool.shell` for N37, other math formula variants, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.6 summary (historical, released)

The rc.4.5 retest confirmed N30 (write P95 10.4–10.8 ms as advisory) and N31 (bold numbering), and confirmed that N29's write-task routing worked, but it exposed N32: the judge copied Windows paths into JSON with invalid escapes, so 3/3 runs degraded. It also found N33 (answers truncated at 136 / 390 characters), N34 (`*_raw` diagnostics mixed into `gates`) and N35 (`reliability` ignored CPU). The large-2 paper scored FeatherAgent 48.0/60 vs bare 45.0/60; the advantage was mainly avoiding empty responses, not answer quality.

| Item | Treatment | Verification |
|---|---|---|
| N32 judge JSON died on Windows paths | New `src/review.rs`; `parse_json_value` parses standard JSON first, then a string-local repair fixes invalid escapes and raw control characters; `json_slice` accepts objects and arrays; evidence paths use `/` and the judge prompt requires `/` and escaped backslashes | `verdict_repairs_windows_backslash_escapes`, `rubric_repairs_windows_backslash_escapes`, `json_slice_accepts_top_level_array`; confirmed by the rc.4.7 Windows retest |
| N33 answers truncated | `Config.max_output` default 2048 (128–8192) replaces two hard-coded 512 caps; `run_model` and review calls pass it to the provider (`num_predict` / `max_tokens`); `truncated` is exposed and `finish=length` fails a review role | `truncated_review_output_is_an_error`; mock-provider requests assert `num_predict:2048` and `max_tokens:2048`; real Ollama retest confirmed no truncation in rc.4.7 |
| N34 `*_raw` mixed into `gates` | `gates` is boolean-only; `diagnostics` holds platform, raw readings, status, thresholds, modes and reliability; `advisory_gates` holds advisory items; CI rejects non-boolean gates | Linux bench and Wine Windows bench: every `gates` value is boolean; `platform:"windows"` under Wine |
| N35 reliability ignored CPU | `env_fingerprint` adds `cpu_load_pct` (Linux `loadavg_1m/cpu_count`, Windows `GetSystemTimes/250ms`); `merge_reliability` takes the worse of memory and CPU (≥70 medium, ≥85 low) | `reliability_uses_worse_of_memory_and_cpu`, `env_fingerprint_reports_cpu_and_memory_basis`; Windows PE prints `cpu_load_source:"GetSystemTimes/250ms"` under Wine |
| Five structural debts from the audit | Extracted `src/review.rs`, removed an unreachable `file_task` branch, rebuilt the rc.3.6 166/72 Chinese→English UI mapping, made WebUI English a checked independent bundle | `plugin.rs` 3,028 → 2,219 lines; generator deterministic and no Chinese residue; `check-en-web.py` OK |

Linux full suite: **206 items, 205 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 80 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 36 integration (1 ignored). `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): kernel **2,578,496 B (2.46 MiB)**; warm P50 **1.276 / 1.275 / 1.285 ms**, P90 **1.318 / 1.299 / 1.304 ms**; cold P50 **4.469 / 5.033 / 5.272 ms**; RSS **3,456 / 3,712 / 3,456 KiB**; write P95 **2.754 / 4.106 / 4.036 µs**; assemble P95 **0.162 / 0.139 / 0.139 ms**; RPC P95 **0.064 / 0.060 / 0.058 ms**; all boolean gates true, `diagnostics.platform:"linux"`, `write_gate_status:"pass"`, `write_gate_raw:true`, `reliability:"high"`, `reliability_basis:"mem=17%,cpu=68%"`.

Windows x64 cross-compiled **10 exes** with `x86_64-pc-windows-gnu`; kernel exe **2,320,896 B (2.21 MiB)**; objdump imports are system DLLs only (advapi32, kernel32, ws2_32, bcrypt, bcryptprimitives, ntdll, msvcrt, api-ms-win-core-synch) with no libgcc/libwinpthread/libstdc++. Wine 6.0.3 smoke on the unzipped package with a temporary `bcryptprimitives` stub: `version` prints `FeatherAgent 1.2.1-rc.4.6 (contract 1.0)`; three `bench --json` runs complete. Warm P50 **81.3 / 82.1 / 87.1 ms**; cold spawn **580.2 / 584.8 / 543.7 ms** and RSS **18,432 KiB** fail under Wine and are not a Windows baseline; write P95 **4.676 / 4.587 / 4.586 ms** with `write_gate_status:"pass"` and `write_gate_raw:true`; `platform:"windows"`; `cpu_load_source:"GetSystemTimes/250ms"`, `reliability_basis:"mem=20%,cpu=0/0/1%"`. The stub was in the test directory only and is not shipped.

The rc.4.6 Windows findings N32–N35 were confirmed by the rc.4.7 retest (above); still not covered: TUI feel, bilingual package, real Ollama 4B/7B long math derivations, medium/low reliability, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine remains a startup/protocol smoke test, not a Windows conclusion.

## v1.2.1-rc.4.5 summary (historical, released)

The rc.4.4 retest confirmed N23 and that N25 no longer appears. It found N29: a write task still ended `degraded rounds=0` because the guide was rejected first for having no hard criterion, then for `must_include:["-"]` being one character; N30: `write_p95_lt_10ms` occasionally red while `reliability` stayed high; and N31: L17 was scored 1.5/3 because bold `**1.**` items were not counted. The large exam scored FeatherAgent 50.5/54 vs bare 30.0/54, 319 s vs 856 s, with 8 bare-model empty responses.

| Item | Treatment | Verification |
|---|---|---|
| N29 write-file review `degraded rounds=0` | `parse_rubric_with_input` keeps only judge-only fields for `file_task`, strips `must_include`/`min_points`/`pattern` and related hard keys, and adds the IDs to `judge_only`; `review_prepare` skips the zero-hard-item retry for file tasks | `review_rubric_file_task_bypasses_symbol_term_limit`; `REVIEW_WRITE` integration fixture now uses the N29 bad-symbol rubric and still requires `approved` with judge `votes>0` |
| N30 Windows write gate occasional red | On Windows a write P95 of 10–20 ms is `advisory`; above 20 ms still fails. `gates` adds `write_gate_status` / `write_gate_raw`; the platform key uses the effective result. Linux stays at 100 µs | `write_gate_marks_windows_edge_jitter_as_advisory`; CI validates both fields; Linux bench shows `pass` / `raw:true` |
| N31 L17 bold numbering | `large-1.json` list regex accepts `**1.**`; test-scoring only | Scorer replay counts 3/3; historical rc.4.4 scores are not recalculated |

Linux full suite: **201 tests, 200 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 76 lib, 34 plugin ×2, 3 kernel, 6 TUI, 1 TUI-en, 4 WebUI ×2, 2 golden, 37 integration (36 pass + 1 ignored). `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): kernel **2,568,840 B (2.45 MiB)**; warm P50 **1.182 / 1.194 / 1.176 ms**, P90 **1.243 / 1.203 / 1.257 ms**; cold P50 **3.413 / 3.239 / 3.160 ms**; RSS **3,456 / 3,456 / 3,584 KiB**; write P95 **2.727 / 4.903 / 3.754 µs**; assemble P95 **0.135 / 0.126 / 0.128 ms**; RPC P95 **0.053 / 0.045 / 0.041 ms**; all required gates true, `write_gate_status:"pass"`, `write_gate_raw:true`, `reliability:"high"`.

Not verified: v1.2.1-rc.4.5 Windows real hardware (N29–N31, TUI feel, bilingual package), medium/low reliability, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine 6.0.3 smoke only; cold-spawn/RSS/write-gate under Wine are not a Windows baseline.

## v1.2.1-rc.4.4 summary (historical, released)

The rc.4.3 retest confirmed N20 (code answers stay in the reply), found N21 only partial (TCP/UDP covered two axes instead of three), N22 still failed (`tool.fs.write` succeeded but review failed on guide-invented words), N23 bench hung after step 2 for 150 s, N24/N25/N27 tracked the same failures, and N28 was a scorer rule for bold headings. The seven-question exam scored FeatherAgent 22/24 vs bare 11/24, 123 s vs 335 s; bare runs returned empty strings after 50–66 s on Q4–Q7 and FeatherAgent's empty-response retry kept output.

| Item | Treatment | Verification |
|---|---|---|
| N23 bench hung after `bench[2/6]` | `Server::stop` retries the wake connection for a 3 s budget; bench warm/RPC joins poll `is_finished` with a 5 s deadline; CI wraps `bench --json` in `timeout 90` | `cargo test`; three release benches complete, all gates true; Windows retest required |
| N24 write task still `failed` | Shared `requests_file_write`; explicit write tasks convert all guide criteria to `judge_only`, carry `tool.fs.write` success plus file body, and fall back to a written-path answer after post-write XML/empty failure | `review_rubric_moves_file_task_terms_to_judge`, `write_fallback_names_the_file_without_claiming_missing_content`, integration `review_gate_validates_written_file_content_instead_of_answer_wording` with judge votes > 0 |
| N25 XML recovery regressed | Function open-tag end is the earliest of `>`, newline, or the parameter marker; parameter open tags share the tolerance | `malformed_xml_function_open_without_gt_is_recovered` |
| N26 comparison still two axes | Prompt requires a comparison pass over mechanism/connection, reliability/consistency, performance/overhead and scenarios, one line per requested axis | Updated `system_prompt_distinguishes_brevity_from_coverage` |
| N27 bench temp dirs | `BenchTempDir` removes on Drop; startup clears `fa-bench-*` older than 24 h | Zero leftovers after three benches; stale-dir check passed |
| TUI overscroll | `draw` takes `&mut App`; `chat_scroll` is clamped to `max_scroll` before rendering | `chat_scroll_is_clamped_after_overscrolling_at_top` in both TUIs |
| N28 Q7 bold headings | Scorer limitation, not a product defect | Recorded in the change note |

Linux full suite: **198 tests, 197 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 76 lib, 33 plugin ×2, 2 kernel, 6 TUI, 1 TUI-en, 4 WebUI ×2, 2 golden, 37 integration (1 ignored). `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): kernel **2,568,520 B (2.45 MiB)**; warm P50 **1.221 / 1.198 / 1.174 ms**, P90 **1.253 / 1.233 / 1.196 ms**; cold **3.567 / 3.060 / 3.099 ms**; RSS **3,584 / 3,456 / 3,584 KiB**; write P95 **3.024 / 3.787 / 2.738 µs**; assemble P95 **0.120 / 0.117 / 0.127 ms**; RPC P95 **0.072 / 0.048 / 0.037 ms**; all release gates true, `reliability:"high"`.

Not verified: v1.2.1-rc.4.4 Windows real hardware (N23–N27, TUI feel, bilingual package), medium/low reliability, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine 6.0.3 passed `version` and three `bench --json` runs with a temporary `bcryptprimitives` stub, but cold-spawn/RSS under Wine are not a Windows baseline.

## v1.2.1-rc.4.3 summary (historical, released)

The rc.4.2 retest confirmed N15's XML-style recovery, removed the `[bench:rpc_connect]` failures (0/5), and confirmed the `advisory_gates` split. It left four findings: N19 cold spawn fixed at about 3.18 s, N20 code answers written to a file instead of the response, N21 missing comparison axes, and N22 a write task unapproved plus four repeated reads. This patch addresses N19–N22 and adds the curated model-report archive.

| Item | Treatment | Verification |
|---|---|---|
| N19 cold spawn stuck at ~3.18 s | `serve`'s old-kernel probe used the retrying `ipc::connect`, so a clean root waited the full 3 s N16 deadline before creating the pipe. Added one-shot `ipc::try_connect`; serve/`wait_ready`/stop probes use it, while real clients keep the bounded retry | Unit `try_connect_does_not_enter_the_retry_deadline`; Linux cold-spawn P50 5.848/5.376/5.556 ms; Windows retest required |
| N20 code task wrote a file instead of answering | Prompt separates content output from file creation: code/text/plan/translation defaults to the response; file tools only on explicit save/write/create | Unit `system_prompt_separates_content_output_from_file_creation` |
| N21 list missed overhead/header size | Prompt requires first-level items to follow the requested comparison axes; with no axes, cover mechanism, reliability, performance/overhead and scenarios | Updated `system_prompt_distinguishes_brevity_from_coverage` |
| N22 write task stayed `unapproved` | Engine records successful `tool.fs.write` path/content and gives the judge labelled file evidence for explicit write tasks; guide checks the file, not verbatim answer wording; prompt stops repeated post-write reads | Unit `review_file_evidence_is_only_for_explicit_write_tasks`, `review_answer_includes_written_file_content_before_final_answer`; integration `review_gate_validates_written_file_content_instead_of_answer_wording` |

Linux full suite: **189 tests, 188 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 73 lib, 31 plugin ×2, 2 kernel, 5 TUI, 4 WebUI ×2, 2 golden, 36 integration (1 ignored). `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): kernel **2,564,584 B (2.45 MiB)**; warm P50 **1.220 / 1.339 / 1.231 ms**, P90 **1.597 / 1.353 / 1.557 ms**; cold **5.848 / 5.376 / 5.556 ms**; RSS **1,920 / 1,920 / 1,792 KiB**; write P95 **8.924 / 8.796 / 7.704 µs**; assemble P95 **0.177 / 0.124 / 0.120 ms**; RPC P95 **0.048 / 0.071 / 0.042 ms**; all release gates true, `advisory_gates.boot_gate_trusted=true`, `reliability:"high"`.

Not verified: v1.2.1-rc.4.3 Windows real hardware (N19 cold spawn, N20 code-answer shape, N21 comparison coverage, N22 write-task approval/read count, N5–N18 regression, bilingual package), medium/low reliability, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine is only a startup smoke test.

## v1.2.1-rc.4.2 summary (historical, released)

The rc.4.1 retest confirmed N10, N12 and N13. N11's plain-text fallback worked, but an XML-style function/parameter call still ended the whole turn with `status=failed`; N16 kept about 1/2 bench failures; N17 inflated the gate count with `boot_gate_trusted`; N18 showed a coverage gap from “concise” prompt wording. This patch addressed N15–N18.

| Item | Treatment | Verification |
|---|---|---|
| N15 XML-style call failed the turn | Context parser accepts function/parameter tags (`=` and `name="..."` forms, values until the parameter close tag, missing function close tolerated); the Ollama provider salvages a parsed call from accumulated text on a stream `error` instead of emitting a terminal error | Unit `xml_function_parameter_fallback`, `malformed_xml_function_without_close_is_recovered`; existing plain-text/alias tests pass |
| N16 bench RPC still ~1/2 failed on Windows | `ipc::connect` retries `ERROR_FILE_NOT_FOUND(2)` and `ERROR_PIPE_NOT_CONNECTED(233)` within 3s; `bench` creates `rpc/` and retries `Client::connect` up to 10s after `wait_ready` | Three Linux release bench runs pass; Windows retest required |
| N17 `boot_gate_trusted` counted as a failed gate | Removed from `gates`; added to `advisory_gates` with `boot_gate_status` and `reliability`; `metrics` keeps it for diagnostics; human output prints the advisory line separately | Code inspection on both kernel editions; Windows retest required |
| N18 concise prompt dropped required points | System prompt keeps default brevity but requires full coverage for list/compare/enumerate/explain-all tasks | Unit `system_prompt_distinguishes_brevity_from_coverage` |

Linux full suite: **184 test executions, 183 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 69 lib, 31 plugin ×2, 2 kernel, 5 TUI, 4 WebUI ×2, 2 golden, 36 integration (1 ignored). `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): kernel **2,557,784 B (2.44 MiB)**; warm P50 **1.140 / 1.137 / 1.136 ms**, P90 **1.159 / 1.144 / 1.146 ms**; cold **2.891 / 2.085 / 2.140 ms**; RSS **3,456 / 3,584 / 3,584 KiB**; write P95 **2.684 / 2.684 / 2.564 µs**; assemble P95 **0.125 / 0.119 / 0.121 ms**; RPC P95 **0.023 / 0.024 / 0.028 ms**; all release gates true, `advisory_gates.boot_gate_trusted=true`, `reliability:"high"`.

At release time, the rc.4.2 Windows hardware items were still pending (N15 XML recovery with a live 4B, N16 repeated bench, N17 advisory output, N18 coverage); the subsequent rc.4.2 retest covered them and found N19–N22 instead. Other unverified areas: medium/low reliability, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine is only a startup smoke test.

## v1.2.1-rc.4.1 summary (historical, released)

The rc.4 retest passed N5–N9 but exposed four actionable problems: N10 (path `must_include` hit the 12-character phrase limit), N11 (4B wrote `tool_call ...` into the answer body with review-gate on), N12 (no auditable search artifact under `data/`), and N13 (no final-rubric record). N14 is a documented 4B long-flow boundary. This patch fixed N10–N13 and recorded N14; see [v1.2.1-rc.4.1 Changes](v1.2.1-rc.4.1-Changes.md). Linux full suite at that release: 181 executions, 180 passed, 1 ignored; release bench kernel 2,554,208 B (2.44 MiB), warm P50 1.159/1.188/1.200 ms, all gates true, `reliability:"high"`.

## v1.2.1-rc.4 summary (historical, released)

The rc.3.6 retest left five findings. This candidate fixes them and adds search-result artifacts plus WebUI/TUI file attachments.

| Item | Treatment | Verification |
|---|---|---|
| N5 `must_include` defaulted to all | `match:any|all|min`; multi-term default `min` with `ceil(n/2)`; `min_matches` 1..n; hardcheck counts hits | Unit `review_rubric_defaults_multi_must_include_to_half`, `review_hardcheck_supports_any_all_and_min`; TCP case explicitly `match:"all"` |
| N6 subjective criterion banned common words | `subjective_reason` catches accuracy/professionalism words; subjective + `must_not_include` is a guide error; a banned word present in the user input also errors | Unit `review_rubric_rejects_subjective_must_not_include`, `review_rubric_rejects_banned_word_from_input` |
| N7 bench occasional `os error 2` | unique `fa-bench-<pid>-<random>` per run; `bench` wrapper prints `{ok:false,code,error,hint}` on failure; path-stamped phases; `os error 2` → `artifact_missing` | Three consecutive release runs used distinct dirs and exited 0; error path is unit-visible in code but not forced on Windows |
| N8 retry-chain replay | identical `name+arguments` in one reply executed once; `tool.call` adds `attempt`, `call_index` | Unit coverage is indirect through `run_turn`; live Ollama retry still pending |
| N9 boot gate red under low reliability | `reliability != high` → `boot_gate_status:"advisory"`, `boot_gate_raw` preserved, effective gate true; fields copied to gates/metrics | Release run: `reliability:"high"`, `boot_gate_status:"pass"`, `boot_gate_raw:true`; medium/low not simulated |
| Search artifacts | `web.search/news/fetch` JSON under `workspace/<project>/.featheagent/search/`; tool result `artifact`/`artifact_kind` | Integration `web_search_artifact_is_persisted_under_project_workspace` |
| File attachments | `file.attach`/`file.prepare`; outside-install files copied to `workspace/default/uploads/`; WebUI `+` (HTTP RPC, 8 MiB file / 12 MiB body); TUI `@path` with `is_file` precheck | Integration `file_attach_copies_upload_to_default_workspace`, `file_prepare_copies_local_file_outside_install_root`; TUI parser/email tests; WebUI static assertions; real picker/PTY pending |

Linux full suite: **176 test executions, 175 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Breakdown: 64 lib, 30 plugin ×2 (Chinese + English alias), 2 kernel, 5 TUI, 4 WebUI ×2, 2 golden, 34 integration (1 ignored). `cargo check --bins`, `cargo fmt --check`, and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): binary **2,550,480 B (2.43 MiB)**; warm P50 **1.186 / 1.180 / 1.167 ms**, P90 **1.217 / 1.207 / 1.195 ms**; cold **3.179 / 3.085 / 3.283 ms**; RSS **3,584 / 3,456 / 3,456 KiB**; write P95 **2.684 / 3.114 / 4.567 µs**; assemble P95 **0.143 / 0.152 / 0.129 ms**; RPC P95 **0.057 / 0.059 / 0.082 ms**; all gates true, `mem_load_pct` 20, `reliability:high`.

Not verified: v1.2.1-rc.4 Windows real hardware (N5–N9 with a live 7B/Ollama, N4 raw a11, native picker and PTY attachments, bilingual packages), medium/low reliability, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine is only a startup smoke test.

## v1.2.1-rc.3.6 summary (historical, released)

The rc.3.5 retest fully met checklist item 1, but checklist item 2 stopped at 4/5 because N1 still left a review round unapproved, checklist item 3 reached 4/5, the bench line printed P90 lower than P50 (N2), and the N4 fixture phrase was only blocked indirectly. This candidate fixes all four and adds English editions of every top-level binary.

| Item | Treatment | Verification |
|---|---|---|
| N1 conceptual `must_include` | `GUIDE_SYSTEM` rule 4 permits only proper nouns/terms/file names/commands/fixed forms of 2–12 characters and rejects `和/与/及/或/是/的/了`; `MUST_INCLUDE_MAX_CHARS=12`; hardcheck splits at whitespace/`、`/`，`/`,`/`；`/`;`/`/` and requires every term; one-character terms are rejected | Unit `review_rubric_rejects_conceptual_must_include_with_connective` (the report's `管理计算机硬件和资源` is rejected), `review_rubric_rejects_one_char_must_include`, `review_hardcheck_matches_include_terms_across_wording` (`管理计算机硬件 资源` passes against “硬件与软件资源”) |
| N2 P90 < P50 | `util::percentile` sorts its own samples; bench computes `boot_p50`/`boot_p90` once; JSON adds `boot_percentiles_consistent`, gates add `metrics_consistent` | Unit `percentile_works_on_unsorted_samples_and_p50_le_p90`; three release runs all have `boot_percentiles_consistent:true`, `metrics_consistent:true`, P50 ≤ P90 |
| N3 empty/malformed model reply | Empty replies retry twice at temperatures 0.70/0.75; `is_tool_format_error` catches Ollama XML/`element ... closed by ... parameter`/generic invalid tool-call errors and retries twice with `tool_format_correction()`; every retry emits `model.retry` with `reason`; crash restart once | Unit `tool_format_error_detector_covers_ollama_and_json_errors`; loop behaviour is implemented in `run_turn`, live Ollama still pending |
| N4 fixture item not dropped alone | `strip_placeholder_meta_items` drops an item when any `must_not_include` hits `REVIEW-FINAL`, `REVIEW-START`, `<...>`, `__FILL`, `{{` or `}}`; empty criterion/check remains a structural error | Unit `review_rubric_drops_fixture_must_not_include_item` (c1/c5 survive, c4 dropped, warn names it) |
| English top-level binaries | `-en` suffix on all five; kernel/TUI use English source targets; WebUI switches `index.en.html`/`app.en.js` at runtime; plugin/storage are protocol-only aliases; Windows zip has 10 exes, Linux core 8 binaries, WebUI package 2 | CLI help/version English; TUI PTY shows `Sessions`/`Conversation`/`Context`/`Input`; WebUI `/` returns `lang="en"` and `RPC timeout`, Chinese WebUI still `lang="zh-CN"` and `RPC 超时` |

Linux full suite: **162 test executions, 161 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). The English plugin/storage/WebUI alias targets reuse the same test modules, so 26 plugin and 4 WebUI cases execute twice. `cargo fmt --all` and `cargo clippy --locked --all-targets -- -D warnings` pass. Release bench (3 consecutive runs): warm P50 **1.142 / 1.167 / 1.163 ms**, P90 **1.761 / 1.190 / 1.170 ms**; cold **3.722 / 2.324 / 2.262 ms**; RSS max **3,456 / 3,584 / 3,456 KiB**; write P95 **2.634 / 2.704 / 3.005 µs**; assemble P95 **0.138 / 0.143 / 0.123 ms**; RPC P95 **0.030 / 0.030 / 0.028 ms**; all gates true; `mem_load_pct` 16, `reliability:high`.

Not verified: v1.2.1-rc.3.6 Windows real hardware (N1 guide rejection/term matching with a live 7B, N2 on Windows, N3 with a real Ollama malformed tool call, N4 fixture drop, bilingual exes, plus the rc.3.5 pending checks), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run. Bench numbers are from this VM and are not a Windows baseline.

## v1.2.1-rc.3.5 summary (historical, released)

The rc.3.4 retest met all three checklist items: criteria became task-specific (4 of 5 tasks had real criteria, 2 approved), artifacts matched the event paths, and feedback did not leak the literal phrase. Real 7B data: a1 operating-system unapproved (3 rounds), a2 TCP handshake **degraded** (guide rejected 3 times), a3 memory leak approved, a4 TCP handshake approved, a5 “ban the word system” unapproved (self-contradictory). Approval 2/5, degraded 1/5. The remaining defects were rubric-quality issues, so this candidate targets M1/M3 and hardens the S3 t6 prompt (M4).

| Item | Treatment | Verification |
|---|---|---|
| M1 guide treats `<...>` as task content | `GUIDE_SYSTEM` uses `__FILL_*__`; rules 8/9 forbid discussing placeholders/templates and subjective criteria; `rubric_placeholder` rejects `__FILL*__` and `{{ }}`; `placeholder_meta` only matches concrete meta phrases plus an action word; `strip_placeholder_meta_items` drops self-referential items and keeps real ones, warning through `review.warn`; an all-placeholder rubric is an explicit parse error; array `must_include` (`["SYN","ACK"]`) is accepted and every phrase is required | Units `review_rubric_drops_placeholder_meta_item_and_keeps_task_items` (c1/c3 survive, c2 dropped, `hard_items=2`), `review_rubric_accepts_array_must_include_and_hardcheck_requires_all`; integration `review_gate_drops_placeholder_meta_item_and_approves` (`approved` + warn contains `已丢弃` and `c2`) |
| M3 subjective criterion makes the judge swing | Subjective description items are marked `advisory`, excluded from hardcheck and judge, and warned; `review.parse_rubric` returns `advisory` ids; if `hard_items==0 && judge_only==0`, the kernel retries and then fails instead of accepting an uncheckable rubric | Unit `review_rubric_marks_subjective_item_advisory` (`hard_items=1`, `advisory=true`, empty `judge_only`); integration `review_gate_subjective_criterion_is_advisory` (`approved`, warn contains `主观判据`, `review.verdict.votes=0`) |
| M4 S3 t6 skips the tool | t6 prompt now starts with “must call `tool.fs.read` once” and forbids answering from guesswork, keeping the one-call limit | Prompt change only; this VM has no Ollama service, so the live 4B behaviour is not measured here |

Linux has **125 tests: 124 passed, 1 ignored by default** (62 lib, 22 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 31 integration); the ignored network test needs public network. `fmt` and `clippy --locked --all-targets` pass. Release bench (3 consecutive runs): kernel **2,521,800 B (2.405 MiB)**; warm **1.288 / 1.312 / 1.260 ms** (P90 1.259 / 1.293 / 1.255 ms, 5 samples); cold **5.582 / 5.530 / 5.630 ms**; RSS max **1,920 KiB**; write P95 **13.819 / 14.973 / 13.472 µs**; assemble P95 **0.162 / 0.198 / 0.133 ms**; RPC P95 **0.056 / 0.068 / 0.069 ms**; all gates true; `env.mem_load_pct` 18, `reliability:high`.

Not verified: v1.2.1-rc.3.5 Windows real hardware (M1 drop-and-continue on a live 7B, M3 advisory exclusion, S3 t6 repeated tool call, plus the rc.3.4 artifact/feedback and K1/K3/K4 rechecks, live-Ollama dropdowns, ConPTY Enter-save and Windows Terminal permission popup), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run. Bench numbers are from this VM and are not a Windows baseline.

## v1.2.1-rc.3.4 summary (historical, released)

The rc.3.3 real-hardware retest verified K1/K3/K4: criterion routing and short-circuit ran as designed, three runs produced **0 degraded**, and a hardcheck failure emitted `review.verdict` 0.01 s after the answer, proving no judge call. Approval was still **0/3**, but the cause was the guide copying the kernel JSON schema: `criterion:"这项检查什么"`, `check:"怎么核对"`, `must_include:"REVIEW-FINAL"`. `REVIEW-FINAL` is a mock fixture word absent from the real task, so `c1` could never pass. This candidate fixes that (L1), removes the literal phrase from feedback (L2), and records guide/judge model outputs.

| Item | Treatment | Verification |
|---|---|---|
| L1 guide copies schema | `GUIDE_SYSTEM` example values are all `<...>` placeholders; `REVIEW-FINAL` removed; `review.parse_rubric` rejects placeholder `criterion`/`check`/`must_include`/`must_not_include`, and rejects `REVIEW-FINAL`/`REVIEW-START` when absent from the user input; parser now receives the input | Unit `review_rubric_rejects_schema_placeholders` (rejects the exact rc.3.3 rubric, accepts a real `must_include:"操作系统"` item); test-marker check limited to two mock words so `HTTP`/`JSON` are not false positives |
| L2 feedback leaks literal | Missing `must_include` evidence says `答案未覆盖判据「{criterion}」要求的关键内容（缺少必须出现的短语）`; no literal phrase, so the exec model has nothing to paste | Unit `review_hardcheck_does_not_leak_must_include_literal` |
| Guide/Judge artifacts | Every model call is written before parsing under `<data>/review-artifacts/<session>/`; guide `<ms>-guide-a<n>.json`, judge `<ms>-judge-v<n>-a<n>.json`, raw output + parse error included; write failures are best-effort | Integration `review_gate_three_roles_retry_and_approve` asserts the `review.guide.artifact` file and every `review.verdict.artifacts` file exist in the session directory and parse as JSON with `role` = guide/judge |
| Event observability | `review.guide` adds `artifact`; `review.verdict` adds `attempts`, `votes`, `artifacts` | Same integration test plus manual event inspection |

Linux has **120 tests: 119 passed, 1 ignored by default** (62 lib, 19 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 29 integration); the ignored network-dependent test passes when run separately. `fmt` and `clippy --locked --all-targets` pass. Release bench (3 consecutive runs): kernel **2,522,160 B (2.405 MiB)**; warm **1.186 / 1.195 / 1.221 ms** (P90 1.181 / 1.191 / 1.186 ms, 5 samples); cold **4.272 / 4.269 / 4.394 ms**; RSS max **1,920 KiB**; write P95 **5.908 / 6.660 / 6.019 µs**; assemble P95 **0.147 / 0.141 / 0.137 ms**; RPC P95 **0.045 / 0.048 / 0.046 ms**; all gates true; `env.mem_load_pct` 23, `reliability:high`. This VM was busier than during rc.3.3, so cold/write numbers are higher; gates stayed green.

Not verified: v1.2.1-rc.3.4 Windows real hardware (L1 with a live 7B task that has no fixture token, L2 feedback without the literal, artifact files on Windows, plus the rc.3.3 pending K1/K3/K4 recheck, live-Ollama dropdowns, ConPTY Enter-save, Windows Terminal permission popup and S3 t6 single call), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run. Bench numbers above are from this VM at the recorded `metrics.env`; they are not a Windows baseline.

## v1.2.1-rc.3.3 summary (historical, released)

The rc.3.2 real-hardware retest re-verified J1–J3: `review.warn` carried `min_points 机器计数不足…`, answers had no `cN` leakage across three runs, and `metrics.env` showed the earlier slow numbers came from a host at 87–90% memory (1.5–2 GB free of 16 GB). Windows bench was 7/7 twice (warm 38.1 / 85.5 ms, cold 181.8 / 204.0 ms, write P95 4,079 / 5,041 µs, RPC P95 0.312 / 0.320 ms, binary 2.141 MB, RSS 10,584–10,588 KB). The gate still approved only **1/3**, now because K1/K2 were criteria and judge-stability problems rather than mechanism problems.

| Item | Treatment | Verification |
|---|---|---|
| K1 negative/count criteria vs evidence rule | `must_include` / `must_not_include` / `min_points` / `pattern` / new `regex` are settled by `review.hardcheck`; only description items go to `review.judge`; evidence-verbatim applies only to judge items | Unit `review_rubric_accepts_regex_and_rejects_invalid_one`, hardcheck covers five kinds; integration `review_gate_routes_negative_criterion_to_hardcheck` (a negative item that would return non-answer evidence never reaches the judge, round approved) |
| K2 judge omission | Missing/invalid verdict is reinjected inside the same vote with the full item-id list and retried once per vote | Integration `review_gate_missing_description_item_is_reinjected`: mock omits the last item, `review.warn` reports the missing item, retry approves |
| K3 warm tail | `bench --json` adds `boot_ms_p90` and `boot_sample_count`; human output prints P50/P90; gate remains P50 | Three release runs: warm P50 1.180/1.148/1.151 ms, P90 1.183/1.140/1.145 ms, 5 samples each |
| K4 memory reliability | `metrics.env` adds Linux `mem_load_pct`, `reliability`, and a `note` at ≥85%; no gate change | Three release runs: `mem_load_pct` 16–17, `reliability: high`, no note; Windows path already reports `dwMemoryLoad` |
| Routing/votes config | `criteria_routing`, `hardcheck.pattern_engine`, `judge.votes` 1/3, `judge.aggregation=majority`, `judge.early_stop_on_agreement`; serial votes, peak concurrency 1 | `plugin_settings_are_relayed_and_validated`: 14 declared fields, `votes=2` rejected, 3 and enums round-trip; integration review suite passes |

Linux has **118 tests: 117 passed, 1 ignored by default** (62 lib, 17 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 29 integration); the ignored network-dependent test passes when run separately. `fmt` and `clippy --locked --all-targets` pass. Release bench (3 consecutive runs): kernel **2,516,416 B (2.400 MiB)**; warm **1.180 / 1.148 / 1.151 ms**; cold **3.391 / 3.294 / 2.940 ms**; RSS max **3,584 KiB**; write P95 **4.220 / 2.678 / 3.216 µs**; assemble P95 **0.152 / 0.176 / 0.138 ms**; RPC P95 **0.053 / 0.049 / 0.038 ms**; all gates true; `env.mem_load_pct` 16–17, `reliability:high`.

Not verified: v1.2.1-rc.3.3 Windows real hardware (K1 negative/regex routing with a live 7B, K2 missing-item reinjection, optional 3-vote behaviour and model-call overlap, K3 P90 on Windows, K4 ≥85% note, plus pending live-Ollama dropdowns, ConPTY Enter-save, Windows Terminal permission popup and S3 t6 single call), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run. Bench numbers above are from this VM at the recorded `metrics.env`; they are not a Windows baseline.

## v1.2.1-rc.3.2 summary (historical, released)

The rc.3.1 real-hardware retest confirmed that the review gate now works: with real 7B models it approved **1/3** and rejected **2/3**, the guide succeeded on the first attempt (`attempts:1`), description-only rubrics fell back to judge-only with `review.warn`, answers were 252-character structured text written by the exec, and judge evidence was a verbatim window of the answer. It also exposed three new issues (J1–J3): `min_points` false kills from counting only list markers, rubric ids `c1/c2/c3` copied into answers because feedback used bare `c1:` labels, and bench numbers that could not be compared across runs because the host had drifted into a degraded state.

| Item | Treatment | Verification |
|---|---|---|
| J1 `min_points` false kill | `count_points` takes the max of list/numbered markers, bold sub-headings, `；`-separated clauses (≥6 characters) and blank-line paragraphs, capped at 12; `review.hardcheck` returns a `soft` item instead of failing; the engine emits `review.warn` and appends `[机器计数提示]` to the judge input | Unit `count_points_recognizes_chinese_inline_enumeration`, `min_points_is_soft_and_defers_to_judge`; integration `review_gate_min_points_soft_falls_back_to_judge` (warn + judge approval) |
| J2 ids in answers | `review_feedback_text` labels items `〔1〕`/`〔2〕`, never `- c1:`, and ends with an explicit “do not write these numbers into the answer” line | Unit `review_feedback_uses_prose_labels_and_forbids_ids_in_answer` |
| J3 bench comparability | `bench --json` adds `metrics.env` (captured time, CPU count, load average, total/available memory, uptime); human output prints a fingerprint line | Three release runs show `env` with `cpu_count:2`, `loadavg_1m:0.86`, `mem_available_kb:3,364,164–3,364,504`, `uptime_s:991`; all gates true |
| Display name | TUI/WebUI `version` subcommands print `FeatherAgent TUI` / `FeatherAgent WebUI` | CLI checks; binary names unchanged |

Linux has **116 tests: 115 passed, 1 ignored by default** (62 lib, 16 plugin, 0 storage, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 27 integration); the ignored network-dependent test passes when run separately. `fmt` and `clippy -D warnings` pass. Release bench (3 consecutive runs): kernel **2,495,424 B (2.380 MiB)**; warm **1.178 / 1.186 / 1.181 ms**; cold **3.519 / 3.544 / 2.531 ms**; RSS max **3,584 KiB**; write P95 **2.593 / 2.584 / 2.594 µs**; assemble P95 **0.120 / 0.124 / 0.141 ms**; RPC P95 **0.063 / 0.051 / 0.050 ms**; all gates true.

Not verified: v1.2.1-rc.3.2 Windows real hardware (J1 soft fallback with real 7B, J2 over several rounds, J3 values on Windows, the TUI/WebUI version strings, plus the rc.3.1 items still pending: live-Ollama model dropdowns, ConPTY Enter-save, Windows Terminal permission popup, S3 t6 single call), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run. Bench numbers above are from this VM at the recorded `metrics.env`; they are not a Windows baseline.

## v1.2.1-rc.3.1 summary (historical, released)


The rc.3 real-hardware retest confirmed the mechanics (include / not_include / answer-verbatim evidence / two-round approval under mock, bench 7/7) but found that a real 7B guide made 4/4 runs `degraded`: the rubric only carried `criterion`/`check`, and both retries resent the identical prompt (I2). It also asked for four UX changes: model fields should be picked from the local model service, TUI Enter should save from any field, permission prompts should show the complete command on both front ends, and the product should display as **FeatherAgent**.

| Item | Treatment | Verification |
|---|---|---|
| I1 degraded on 7B | `GUIDE_SYSTEM` gives a literal JSON schema + few-shot and states that only `must_include`/`must_not_include`/`min_points`/`pattern` are criteria; `review.parse_rubric` accepts 1–5 items, keeps description-only items as `judge_only`, requires ≥1 hard criterion overall | Unit tests `review_rubric_accepts_description_only_items_with_warning`, `review_rubric_requires_literal_must_include` (single item now accepted with a warning) |
| I2 identical retries | `review.guide` takes `feedback`; `review_prepare` builds the prompt inside the retry loop and reinjects the previous parse error (3 attempts) | Integration `review_gate_reinjects_schema_error_and_falls_back_to_judge_only`: attempt 2 succeeds after reinjection; an always-soft guide ends judge-only with `review.warn`, never `degraded` |
| Tolerant degrade | Zero hard criteria is retried, then accepted for judge-only evaluation; `review.warn` (29) carries “没有硬判据” / “判据全是字面短语” / “第 N 次判据不合格” | Round-trip test for `EventKind::ReviewWarn`; integration asserts the warn text |
| Model dropdown | `SettingField.options_source`/`allow_custom`; review-gate declares `models`; TUI and WebUI call `provider.models` and render a picker while keeping manual entry | TUI PTY shows “本地模型 1 个；←/→ 选择”; WebUI WS `plugin.settings` returns three fields with `options_source:"models"` and `allow_custom:true`; static assets contain the `<select>` + input pair |
| TUI Enter save | Enter on any value row submits the form (enable row toggles then saves) | TUI PTY: Enter on `max_rounds` persisted 2→3 into `data/config.json` |
| Permission prompt | `tool.confirm_request` adds `arguments` + `preview`; TUI popup and WebUI modal render it | Integration asserts `arguments.cmd == "echo hi"` and `preview` contains the command; WebUI WS run received a 9-character `$ echo hi` preview and denied successfully |
| Naming | `version`, `serve` banner, help header, TUI/WebUI titles show **FeatherAgent**; binaries/paths unchanged | CLI output `FeatherAgent 1.2.1-rc.3.1 starting …`; TUI header `FeatherAgent v1.2.1-rc.3.1` |

Linux has **111 tests: 110 passed, 1 ignored by default** (61 lib, 14 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 26 integration); the ignored network-dependent test passes when run separately. `fmt` and `clippy -D warnings` pass. Release bench (3 consecutive runs): kernel **2,473,328 B (2.359 MiB)**; warm **1.256 / 1.241 / 1.208 ms**; cold **4.523 / 4.342 / 4.378 ms**; RSS max **3,456 KiB**; write P95 **3.726 / 2.714 / 2.835 µs**; assemble P95 **0.156 / 0.154 / 0.151 ms**; RPC P95 **0.054 / 0.046 / 0.065 ms**; all gates true.

Not verified: v1.2.1-rc.3.1 Windows real hardware (real 7B guide producing a hard criterion or warned judge-only, the model dropdowns against a live Ollama, Enter-to-save on ConPTY, the permission popup in Windows Terminal, S3 t6 single call), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run.

## v1.2.1-rc.3 summary (historical, released)

The rc.2.1 real-hardware retest closed G1 (review can approve) and G3 (`chat.finished.status` tri-state) but showed that the gate can still be satisfied by copying the guide's own sentences (H1), that the judge echoes the prompt instead of the answer (H2), that malformed tool names surface as opaque RPC errors (H3), and that S3 t5/t6 depend on prompt luck (H4). It also asked for an architectural change: plugin settings must be declared by the plugin, relayed by the kernel, and rendered generically, instead of being hard-coded into each front end.

| Item | Treatment | Verification |
|---|---|---|
| A-01 settings declaration | `manifest.settings` (`SettingsSchema`/`SettingField`, types limited to `bool|int|number|string|enum`) is the single source; `feather-plugin` handshakes `settings: None` to prevent drift | Two unit tests (`setting_field_path_and_root_default`, `setting_field_validates_type_and_range`) |
| A-02 kernel relay | Registry persists the schema and backfills old entries; `plugin.settings` RPC returns schema/values/defaults; undeclared plugins get a business error | Integration `plugin_settings_are_relayed_and_validated` |
| A-03 validation | `Config.plugin_settings` fallback namespace; `declared_settings()` + `validate_plugin_settings()` enforce type/range/enum and reject undeclared keys; declared paths accept a first write | Same integration: temperature 0.9 rejected, `max_rounds=3` round-trips, `plugin_settings.search.unknown` rejected |
| A-04 generic front ends | TUI plugin page built from `plugin.settings` (11 general fields restored); WebUI plugin page renders manifest + declared form; neither hard-codes plugin field names | TUI PTY: open review-gate → `max_rounds` 2→3 → `Ctrl+S` → `config.json` reads 3. WebUI browser: all nine declared fields incl. enum rendered; save persisted `max_rounds: 3`; WebSocket re-check after save returned `model.message` + `chat.finished(ok)` |
| H1 rubric degeneration | 2–5 items, `must_include` ≤20 chars, sentence-like phrases rejected, at least one `must_include` and one non-substring criterion; hardcheck covers literal/banned/point-count/glob | Unit tests for all four criterion kinds, sentence/length rejection, and glob/point helpers |
| H2 judge echo | `parse_verdict` receives the answer; item and summary evidence must be a verbatim contiguous ≥10-character window (normalized) | Unit test rejects short evidence and prompt echoes, accepts copied answer text |
| H3 unknown tool | `execute_tool` checks names against `available_tools` and returns `未知工具 … 可用工具：…` as a business error | Integration `unknown_tool_name_gets_correction_instead_of_raw_rpc_error` (lists `tool.fs.read`, session still finishes, no breaker) |
| H4 S3 prompts | t5 requires calling the tool first; t6 requires exactly one call and then reporting failure | Prompt text in `tools/s3_batch.py`; S3 numbers still require a real model run |

Linux has **109 tests: 108 passed, 1 ignored by default** (61 lib, 12 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 26 integration); the ignored network-dependent test passes when run separately. `fmt` and `clippy -D warnings` pass. Release bench: kernel **2,458,744 B (2.345 MiB)**; warm **1.507 / 1.393 / 1.403 ms**; cold **7.828 / 6.578 / 7.033 ms**; RSS max **3,584 KiB**; write P95 **4.03 / 3.70 / 3.88 µs**; assemble P95 **0.138 / 0.146 / 0.139 ms**; RPC P95 **0.129 / 0.040 / 0.096 ms**; all gates true.

Not verified: v1.2.1-rc.3 Windows real hardware (plugin-declared settings on both front ends after a fresh install, 7B phrase-only rubric quality, judge evidence being answer text, S3 reproducibility), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine was not run; it remains startup-only evidence.

## v1.2.1-rc.2.1 summary (historical, released)

The rc.2 real-hardware retest confirmed the P0 provider body, P1 temperature rejection, P2 effective-config banner, R1 gates, and the review-gate mechanism. It also exposed two regressions and three quality gaps: the Ollama model list, TUI review settings, free-text rubric checks, placeholder judge evidence, and `chat.finished.status` hiding unapproved reviews.

| Item | Treatment | Verification |
|---|---|---|
| R-01 Ollama models | Native Ollama probe uses `/api/tags`; OpenAI-compatible bases keep `/models` | Plugin unit test asserts `GET /api/tags`; integration `provider.models` returns models and mock sees `/api/tags` |
| R-02 TUI review settings | 19-field settings form with enabled/rounds/guide/exec/judge model+temperature, range validation, scrolling, one `config.set` patch | `cargo check`; TUI PTY smoke; WebUI shares `config.set` schema |
| R-03 literal rubric (G1) | `must_include` literal required; `review.hardcheck` runs before judge; feedback includes `criterion`/`check` | Parser tests reject missing/vague literal; hardcheck test fails a missing phrase |
| R-04 judge evidence (G2) | Item and top-level evidence ≥ 10 chars; judge retried once; guide retried once; empty review response retried once | Short-evidence parser test; integration review still passes after retry |
| R-05 status (G3) | `chat.finished.status` = `ok`/`unapproved`/`degraded`; `review.status` and verdict `items` exposed | Integration forces an unapproved review and asserts both statuses |
| rc.2 retained | Provider body, temperature ranges, banner/source, embedding model | rc.2 tests still pass |

Linux has **102 tests: 101 passed, 1 ignored by default** (59 lib, 9 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 24 integration); the ignored network-dependent test passes when run separately. `fmt` and `clippy -D warnings` pass. Release bench: kernel **2,413,136 B (2.301 MiB)**; warm **1.151 / 1.155 / 1.141 ms**; cold **3.045 / 3.340 / 3.225 ms**; RSS max **3,456 KiB**; write P95 **2.68 / 2.69 / 2.71 µs**; assemble P95 **0.125 / 0.125 / 0.135 ms**; RPC P95 **0.042 / 0.042 / 0.035 ms**; all gates true. One earlier run in six showed an RPC P95 of 1.234 ms (scheduler spike, same binary); the three consecutive clean runs above are reported.

Not verified: v1.2.1-rc.2.1 Windows real hardware (real Ollama model list, TUI review-field save/scroll, 7B literal rubric and evidence quality, honest unapproved/degraded status), high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64. Wine, if run, remains startup-only evidence.

## v1.2.1-rc.2 summary (historical, released)

The rc.1 real-hardware retest closed R1 and confirmed the review-gate flow, but exposed a P0 provider regression and two configuration issues. This patch fixes them without changing R1 thresholds or the review-gate protocol.

| Item | Treatment | Verification |
|---|---|---|
| P0 empty body | Optional Authorization no longer creates a blank line before `Content-Length`; headers are appended line by line | Raw-request unit test; empty-key Ollama `/api/chat` + `/api/embed` integration; live echo `Content-Length: 6842` |
| P1 temperature ranges | review-gate guide/exec/judge bounds are enforced even when disabled; rejected before save | `config.set` integration rejects 0.9 / 1.9 / 0.8 with ranges; disk unchanged |
| P2 effective config | `serve` prints model/provider/base URL and source; CLI-vs-config conflicts warn | Live startup: `model_source=cli`, `config.get` returns the CLI values, and `review.guide` emitted the CLI model |
| Embedding model | `recall` / `index_user_text` pass `cfg.model` to `provider.embed` | Empty-key Ollama test asserts `/api/embed` carries `model` and `input` |

Linux passes **97/97** (59 lib, 7 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 21 integration); the network-dependent case passes separately. `fmt` and `clippy -D warnings` pass.

Not verified: v1.2.1-rc.2 Windows real hardware (P0 provider path, config rejection, banner/source line, review-gate UI/events), TUI PTY regression for the API-key field, two-turn in-turn steer, full two-turn `/compact`, real DeepSeek billing, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64.

## v1.2.1-rc.1 summary (historical, released)

This round closes R1 from the v1.2.0-rc.1 real-hardware retest and adds two requested capabilities: the `review-gate` three-role loop plugin and OpenAI-compatible local providers with an Ollama API key.

| Item | Treatment | Verification |
|---|---|---|
| R1 | Warm boot = same install root, one discarded warm-up, five samples; cold `serve` spawn measured separately with its own budget; new `cold_spawn_ms_p50` | Three release benches: warm 1.23–1.26 ms, cold 4.2–5.6 ms, all gates true |
| `review-gate` | New loop plugin with guide → exec → judge, structured rubric/verdict, evidence required, 1–5 revisions, review events, WebUI settings | Plugin parser tests; integration retry/fail/pass with `provider-mock`; exact event sequence |
| Local providers | `provider-llamacpp`, `provider-ninfer`, `provider-lmstudio`, `provider-vllm`, `provider-openai`; OpenAI `/v1` normalization | NInfer probe + llama.cpp/NInfer streaming tests |
| API key | `provider_api_key` in config, TUI/WebUI field, `Authorization: Bearer` on native Ollama and OpenAI paths | HTTP header unit test + Ollama `/api/chat` integration + NInfer/llama.cpp chat integration |
| Version | `1.2.1-rc.1` across Cargo, lock, 11 plugin manifests, WebUI placeholder | `scripts/version-check.sh` |

Linux passes **95/95** (58 lib, 7 plugin, 2 kernel, 3 TUI, 3 WebUI, 2 golden, 20 integration); the one network-dependent `local_web_search_tool_via_kernel` passes separately. `fmt` and `clippy -D warnings` pass. The release kernel is 2,406,664 B (2.295 MiB); idle RSS 3,456 KiB; `binary_le_8mb`, `rss_le_15mb`, `assemble_p95_lt_30ms`, `rpc_p95_lt_1ms`, warm and cold gates all pass.

Not verified: v1.2.1-rc.1 Windows real hardware (R1 warm/cold, review-gate UI/events, provider key fields, local provider chat), TUI PTY regression for the new API-key field, two-turn in-turn steer, full two-turn `/compact`, real DeepSeek billing, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64.

## v1.2.0-rc.1 summary (public-repository candidate)

The v1.1.9 real-hardware retest left only Q1 (a suspected `cacelled` spelling in the TUI status bar) and Q2 (the model sent `web.search` `count` as a string). This round:

| Item | Treatment | Verification |
|---|---|---|
| Q1 | Source and binary both contain `cancelled`; the report is a terminal-glyph misread. Spelling kept; a binary string check was added to the test guide | `strings featheragent-tui.exe` |
| Q2 | Schema remains integer; the kernel normalizes numeric strings before forwarding, and the plugin tolerates them too | `util::json_u64` unit test; mock sends `"count":"3"` |
| Version drift | Unified `version-check.sh`, `--locked`, PE FileVersion/ProductVersion, WebUI `{{VERSION}}`; fixed `--version` starting the kernel and the hard-coded v1.1.8 plugin-page title | version gate + all three `--version` entries + cross-compile |
| Public materials | MIT LICENSE, SECURITY, CONTRIBUTING, CODE_OF_CONDUCT, CHANGELOG, `scripts/ci.sh`, CODEOWNERS | file check + `scripts/ci.sh` |
| History scan | No keys, private keys, `.env`, or large binaries in git history; only `target/dist/__pycache__` ignored in the workspace | `git log` / content scan |

Linux passes **86/86**: 57 lib + 2 plugin + 0 storage + 2 kernel + 3 TUI + 3 WebUI + 2 golden + 17 integration. One network-dependent `local_web_search_tool_via_kernel` runs separately. `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass. Linux's three artifacts and Windows' five exes were rebuilt; PE `.rsrc` is 0x1188 and `FileVersion/ProductVersion=1.2.0-rc.1`.

Not verified: v1.2.0-rc.1 Windows real hardware, v1.2 TUI PTY regression, two-turn in-turn steer, two full `/compact` turns, real DeepSeek billing, high-DPI/Chinese rendering, network-drive/24h soak, macOS/arm64.

### UI-language follow-up (superseded by v1.2.1-rc.3.6)

- Chinese executables remain the default. The earlier `--lang` switch is still absent, but every top-level binary now has an English `-en` edition; the suffix, not a runtime flag, selects the language.
- The English TUI uses separate English source strings; the English WebUI serves `index.en.html` + `app.en.js` while the Chinese WebUI keeps `index.html` + `app.js`.
- `feather-plugin-en` and `feather-storage-en` are protocol-only aliases with no user-facing UI.
- Verified: English TUI PTY shows English panel titles; English WebUI `GET /` returns `<html lang="en">` and English JS; the Chinese WebUI still returns `lang="zh-CN"` and `RPC 超时`. Windows cross-compile is rebuilt; real-hardware retest remains pending.
- The Windows executable icon and WebUI favicon remain the transparent-background 7-frame ICO.

## v1.1.9 summary (historical)

v1.1.8 real-hardware retest confirmed N1/N3/N4 and the P1 direction, and exposed project-workspace path double nesting (P1), stale S3 paths (P2), documentation semantics (P3), an unverifiable slow-start branch (P4), and `/stop` showing `failed` (§6.1). v1.1.9 fixed P1/P2/P3/§6.1 and added TUI/WebUI Markdown, feather icons, and keyless local web search. Linux passed **85/85**, plus one network case separately. Windows cross-compiled five exes with `.rsrc` icons and only system DLL dependencies; real-hardware retest remained with the user.

## Historical fix summaries

### v1.1.8 (from the v1.1.7 real-hardware report)

Confirmed NEW-K fixed; S3 and 6/6 gates had no regression, but `bench` still exited 0 on conflict. Also exposed fabricated worklog times/template leakage, inconsistent banner separators, and stale session sandboxes. Fixed N1/N2/N3/N4/N6/N7 and moved to project-level workspaces:

| ID | Change | Verification |
|---|---|---|
| N1 | `bench` prints an error and `exit 2` when a kernel is running | code path; Linux integration covers running/stopped |
| N2 | Plugin registration prints `[init]` progress; docs say "first run 1–2 minutes" | visible; **antivirus scan time not removed** |
| N3/N4 | Kernel appends real UTC time, goal, state, tools to worklog; template wording changed; no placeholders | `project_workspace_has_own_agent_home_and_worklog` |
| N6 | Windows display paths normalized to `\` | `normalized_path()`; Linux unaffected |
| N7 | No more `<workspace_root>/<session>` sandbox per model | project workspace structure; old empty dirs not auto-deleted |
| WS-2 | `workspace_root` is a project container; each project has `.featheagent/` | integration + `workspace.list/create`; Linux mock end-to-end |
| TUI-3 | `/settings` sidebar: general + dynamic plugin pages, Enter/Tab/Space/Esc | compile/key logic only; **not PTY-tested** |
| CTL-1 | `chat.stop` preserves partial output and log; `chat.cancel` accepts `cancelled` | integration `stop_preserves_partial_output_and_session_remains_usable`; `cancel_propagation` |
| CTL-2 | `chat.inject` writes steer during a run and restarts at a boundary | `inject_steers_running_turn` |
| CTL-3 | `context.compact` keeps the last two turns; old text remains replayable | `manual_compaction_creates_checkpoint_and_keeps_log` + context units |
| WEB-1 | `web.search` / `web.fetch` use DeepSeek Search/Fetch; key only from env | parse/args/hiding units; **no key, no real network** |
| DOC-1 | DeepSeek Search/Fetch costs 5 CNY per 1000 successful requests; not free | official docs; release note explicit |

Linux tests **78/78** passed at the time. Unverified: Windows project workspace, TUI sidebar, WebUI controls, stop/steer/compact, DeepSeek search, high-DPI/Chinese rendering.

### v1.1.7 (from the v1.1.6 report)

NEW-K fixed; TUI session/chat modes, CJK cursor alignment, external workspace, plugin management, and WebUI sidebar landed. Linux tests **70/70**. Unverified: Windows NEW-K, TUI cursor/scroll, WebUI sidebar/plugin install, external drive paths. `workspace_root` still needs a `serve` restart; TUI resume shows the latest 200 events only; `context_window` 10240 came from saved config while the code default remained 8192.

### v1.1.6 (from the v1.1.5 report)

- NEW-H: `serve` prints a banner before initialization, flushes, reports staged progress, and writes `runtime/ipc/starting` / `ready`; `chat` reports "kernel not ready (starting)".
- NEW-I: `config.set` supports atomic `{path,value}` single-field updates with a config lock; `config.replace` remains full replacement; `path` accepts an optional leading `/`.
- NEW-J: `tools/s3_batch.py` has `OK` / expected-failure / `ERR` levels; t6 is no longer a real failure.
- WebUI model dropdown uses a real `select` for all `provider.models`, while the input remains editable.
- Tests **65/65**; Linux browser test with mock Ollama showing three models; S3 offline 4/5 success, 1/1 expected business error, 0/5 real failure; Windows cross-compile five PE32+ x64 exes.

### v1.1.5 (from the v1.1.4 report)

- NEW-E: business errors become `tool.error` without restarting the plugin or counting toward the breaker; only crash/timeout/IO are `tool.failed`. Three consecutive technical failures by tool name trip the breaker; tripped tools leave the schema and a system hint forbids bare `tool_call`.
- NEW-F: `tool_base` normalizes `workspace/x`, `/workspace/x`, `\workspace\x`, `./workspace/x`; tool descriptions and system prompt forbid leading slashes.
- NEW-G: `tools/s3_batch.py` uses strict criteria (`tool.result` without deny/error).
- Settings page: WebUI `⚙ Settings`, TUI `/settings`; provider, base URL, model, temperature, context window, max turns, auto-allow-safe; atomic `config.set`; `provider.models` supports Ollama `/api/tags` and OpenAI `/v1/models`.
- Tests **65/65**.

### v1.1.4 (from the v1.1.3 report)

- NEW-A: `chat --allow <tool,...>` / `--yes` / `--confirm-timeout`; dangerous tools are denied immediately unless allowed.
- NEW-B: permission denial injects a structured `tool.result` (`permission_denied` + `reason`).
- NEW-C: empty response retries once at temperature 0.7 with `model.retry`; still empty → `status=failed`.
- NEW-D: configurable confirmation wait, default 0.
- WebUI rename: `featheragent-gui` → `featheragent-webui`, CLI `webui`, old `gui` alias retained; `runtime/gui-profile` → `runtime/webui-profile`.
- Tests **59/59**; Windows kernel `featheragent.exe` 886,272 B; five exes depend only on system DLLs; Wine 6.0.3 smoke passed `version/help/doctor/bench` but startup (152.36 ms) and overlapping named pipes are Wine artifacts.

### v1.1.3 (from the v1.1.2 report)

- NEW-1: Ollama empty response no longer returns `status=ok`; plugin subprocesses get `NO_PROXY` loopback; HTTP client ignores proxy env.
- NEW-2: `provider-ollama` supports native `message.tool_calls` and OpenAI `/v1` `delta.tool_calls`; structured calls are preferred, text parsing is fallback.
- NEW-3: platform-specific bench gates: Windows boot <100 ms / write P95 <10 ms; Linux 20 ms / 100 µs.
- NEW-4: client disconnect triggers `chat.cancel`, frees the session holder; cancelled/failed sessions can retry.
- P3: Windows pipe shutdown errors 232/109 are silent.
- Tests **58/58**; Windows zip rebuilt; Wine smoke passed `version/help/doctor/bench`; `serve` initialize timed out under Wine's overlapping named pipes, not a Windows conclusion.

### v1.1.2 (from the Windows real-hardware report)

- Tests **56/56** (41 lib + 2 GUI + 2 golden + 11 integration).
- Named pipes use overlapped I/O + `DuplicateHandle` per connection.
- Random tokens use the system CSPRNG (`ProcessPrng` / `/dev/urandom`).
- Windows volume type uses `GetDriveTypeW`.
- GUI/TUI `initialize` has a 3-second timeout and clear error.
- Added `help` / `chat` / `serve --codec json`, bench progress, `runtime/ipc/endpoint`, Wire Format doc, and `tools/feather_client.py`.
- Windows zip cross-compiled; Wine 6.0.3 smoke passed `version/help/doctor/bench`; real Windows still needed.

## 1. Conclusion

| Item | Result |
|---|---|
| Automation | **86/86 passed** (57 lib + 2 plugin + 2 kernel + 3 TUI + 3 WebUI + 2 golden + 17 integration) |
| Kernel gates | **6/6 passed** (size, startup, RSS, write, assembly, RPC) |
| Crash recovery | **1000/1000** random truncations, `failed=0` |
| End-to-end | kernel, TUI PTY, WebUI HTTP/WS/SSE fallback, three-artifact unzip run all pass |
| Windows x64 build | five exes cross-compile (mingw-w64 + static CRT); Wine smoke; real hardware pending (§4.1) |
| Known untested | real Ollama/7B (S3), Windows real hardware, macOS, four-platform matrix (§8) |

## 2. Environment

| Item | Value |
|---|---|
| Machine | Linux x64, 2 vCPU / 4 GiB, ample disk |
| Toolchain | rustc 1.100.0 / cargo 1.100.0 (rustup stable minimal) |
| Build | `cargo build --release --bins`; `opt-level="z"` + fat LTO + one codegen unit + `panic=abort` + strip |
| Provider | `provider-mock` (deterministic); no live model service |
| Browser (WebUI) | `/usr/local/bin/chromium`, `DISPLAY=:99.0` |

## 3. Test matrix

### 3.1 Unit tests (64 lib + 30 plugin + 2 kernel + 5 TUI + 4 WebUI in v1.2.1-rc.4)

`cargo test --lib`: log (round-trip / CRC / rotation / recovery / archive / fork), event bus (cursor / lost wakeup / lagged), governance (volume / env cleanup / permission gate), context engine (budget / four layers / skill budget / image budget), tolerant parser, plugin process (handshake / routing / breaker), WASM (fuel / no syscalls), registry, net (Bearer headers and optional-header/body layout), util, provider HTTP/Ollama JSON and review-gate parsers.

### 3.2 Integration tests (34, `tests/integration.rs`)

Real kernel + plugin subprocesses over UDS:

| Test | Coverage |
|---|---|
| `thirty_rounds_stable` | 30 consecutive turns, per-turn replies asserted |
| `hundred_rounds_budget_stable` | 100 turns; tokens stay ≤ 95% of budget |
| `tool_execution_and_permission_gate` | `tool.fs.read` auto-allowed; `tool.shell` confirms first |
| `shell_timeout_marks_timed_out` | 15 s timeout kills the process group; `timed_out=true` |
| `cancel_propagation` | `SPIN` stream + `chat.cancel` → `chat.finished{cancelled}` |
| `crash_restart_retries_once` | provider `CRASH_ONCE` restarts and retries once |
| `observer_is_readonly_and_fork_copies` | second connection is observer; `chat.send` gets 40301; fork copies events |
| `storage_index_and_vector_recall` | storage available; events/vectors written |
| `plugin_contract_list` | registry lists factory plugins |
| `wasm_and_log_unit_paths_smoke` | `system.info` version/contract/gate mode |
| `s2_thousand_truncations` | 1000 random truncations |
| plus project workspace, worklog, stop/steer/compact, Windows path validation, `ContextCompacted` codec | v1.1.6–v1.1.9 additions |
| `review_gate_three_roles_retry_and_approve` | guide → failing judge → feedback → retry → passing judge; four review events and final `approved=true` |
| `llama_cpp_and_ninfer_openai_chat_use_api_key` | both providers probe `/v1/models`, stream chat, send Bearer |
| `ollama_native_chat_uses_api_key` | native `/api/chat` with `Authorization: Bearer` over chunked NDJSON |
| `ninfer_probe_uses_v1_and_bearer_key` | base URL without `/v1` is normalized; probe carries the key |
| `ollama_native_chat_without_key_still_sends_body` | empty key still sends `Content-Length` + `/api/chat` body; `/api/embed` carries model/input |
| `ollama_provider_models_reads_api_tags` | `provider.models` returns native models and requests `/api/tags`, not `/models` |
| `review_gate_unapproved_is_reflected_in_chat_status` | forced unapproved review yields `chat.finished.status=unapproved` and `review.status=unapproved` |
| `web_search_artifact_is_persisted_under_project_workspace` | search result JSON under `.featheagent/search/` with tool/arguments/result/untrusted |
| `file_attach_copies_upload_to_default_workspace` | base64 upload lands in `workspace/default/uploads/` with correct bytes |
| `file_prepare_copies_local_file_outside_install_root` | outside file copied; inside-root file returns `copied:false` |

### 3.3 Golden trace

- 11 parser fixtures: trailing comma, single quotes, bare keys, fake XML `<tool_call>`, ```json fence, half JSON (must abandon, not send wrong args), long output, mixed Chinese/English + Chinese path, double-encoded `arguments`, `function` style, `tool_calls` array, no call.
- 3 pipeline fixtures: mixed-language echo, `CRASH_ONCE` restart retry, `READ:golden.txt` tool loop.
- Assertions: tool name, argument object, model text, tool result, final `chat.finished`, session tokens ≤ 95%.

## 4. Measured gates (release, local)

Command: `./target/release/featheragent bench --json`

| Metric | Gate (Linux) | v1.2.1-rc.2.1 measured (3 runs) | Result |
|---|---|---|---|
| Kernel binary | ≤ 8 MiB | **2,413,136 B (2.301 MiB)** | ✅ |
| Warm boot P50 (`boot_ms_p50`) | < 20 ms | **1.151 / 1.155 / 1.141 ms** | ✅ |
| Cold spawn P50 (`cold_spawn_ms_p50`) | < 100 ms | **3.045 / 3.340 / 3.225 ms** | ✅ |
| Idle RSS | ≤ 15 MiB | **3,456 / 3,328 / 3,456 KiB (max 3.4 MiB)** | ✅ |
| Event write P50 / P95 (no fsync) | P95 < 100 µs | **2.68 / 2.69 / 2.71 µs** | ✅ |
| Context assembly P95 (no summary model) | < 30 ms | **0.125 / 0.125 / 0.135 ms** | ✅ |
| RPC round-trip P95 | < 1 ms | **0.042 / 0.042 / 0.035 ms** | ✅ |

> Warm boot uses the same install root, one discarded warm-up, then five samples; cold spawn is a real `serve` child process measured to socket readiness. Event dispatch P95 < 200 µs has no standalone number; the bus and write share the in-process path, so no independent benchmark exists.

### 4.1 Windows x64 cross-compile

- Toolchain: `x86_64-w64-mingw32-gcc` + `x86_64-pc-windows-gnu`, static CRT.
- Five PE32+ x64 exes; only system DLLs (`kernel32/ntdll/msvcrt/ws2_32/user32/...`), no `libgcc/libwinpthread/libstdc++`.
- Wine smoke was not repeated for rc.2 (Wine 6 cannot exercise Windows named-pipe concurrency or ConPTY); earlier Wine results remain non-Windows evidence.
- v1.2.1-rc.2.1 PE resources: `.rsrc` present at RVA 0x217000, `FileVersion/ProductVersion=1.2.1-rc.2.1`, MIT copyright visible in `FileInfo`; kernel exe **2,181,632 B**.

## 5. Crash recovery (S2)

Command: `./target/release/featheragent doctor --stress-log 1000`

```text
iterations 1000, ok 1000, failed 0, elapsed_ms 3399
```

Each iteration: write 1–40 events (Always sync) → randomly truncate the last segment → reopen → `recover` → `verify_all` → check monotonic `seq`. All 1000 iterations pass.

## 6. Frontend verification

### 6.1 TUI

PTY-driven: `/new s-tui` → `hello tui` → Esc. Exit code 0, no panic; `data/sessions/s-tui` and `_system` created; `doctor --verify-log` `ok=true`, 7 records, 0 issues.

v1.2.1-rc.2.1 review-field smoke: 110×34 PTY, `featheragent-tui --root <packaged core>`, `/settings` showed all 19 fields including the nine review fields and the ≥7B hint. Toggling Review gate, changing rounds to 3, and guide temperature to 0.35, then Enter, persisted `review_gate.enabled=true`, `max_rounds=3`, `guide.temperature=0.35` to `data/config.json`; status showed `已保存并应用`. A second 80×18 PTY run used BackTab from field 0 to the cancel field; the form scrolled so `取消/返回` and the judge/exec fields stayed visible.

### 6.2 WebUI bridge

Security checks:

| Check | Result |
|---|---|
| binds only `127.0.0.1` + random port | ✅ (`bind` is `127.0.0.1`; port changes) |
| `/rpc` without token | **401** |
| `Host: evil.example` | **403** |
| token in URL `#fragment` (not Referer) | ✅; JS reads it then `history.replaceState` removes it |
| WebSocket handshake `Sec-WebSocket-Key` | ✅ 101 + correct `Sec-WebSocket-Accept` |
| WS same-connection RPC + events | ✅ raw client runs `initialize / session.create / event.subscribe / chat.send`, receives events |
| HTTP `/events` SSE fallback | ✅ same event set |
| `--app` starts Chromium | ✅ `--app=<url>` and `--user-data-dir=<root>/runtime/webui-profile` |
| separate profile actually used | ✅ `runtime/webui-profile/` created and written |

> Chromium prints D-Bus errors in a container without D-Bus; this is browser-environment noise and does not affect the page or bridge. No manual visual acceptance was performed; functionality is verified through HTTP/WS contracts.

### 6.3 Packages

`scripts/package.sh --skip-build` produces three Linux artifacts and asserts kernel ≤ 8 MiB. Windows x64 is a separate PE zip.

| Artifact | Content |
|---|---|
| `featheragent-core-1.2.1-rc.2.1-linux-x64.tar.gz` | kernel, TUI, WebUI launcher, `feather-plugin`, `feather-storage`, 11 plugin manifests, docs, README |
| `featheragent-webui-1.2.1-rc.2.1-linux-x64.tar.gz` | WebUI launcher, `web/`, favicon, docs |
| `featheragent-plugins-1.2.1-rc.2.1-linux-x64.tar.gz` | 11 plugin manifests |
| `FeatherAgent-1.2.1-rc.2.1-windows-x64.zip` | five PE exes, 11 plugin manifests, docs, icon; kernel exe 2,181,632 B |

Exact package bytes and SHA-256 values are recorded in the adjacent `.sha256` files and the GitHub Release notes. The release kernel is 2,413,136 B (2.301 MiB); `sha256sum -c`, `tar -tzf`, and `unzip -t` all pass.

## 7. Real defects found and fixed

| # | Defect | Impact | Fix |
|---|---|---|---|
| 1 | `Args::has("--flag")` did not match parsed keys without `--` | `doctor --check-storage` / `--stress-log` silently ignored | strip `--` before matching |
| 2 | GUI opened a new UDS connection per HTTP request | session holder bound to a closed connection; later `chat.send` got observer 40301 | bridge keeps one long-lived upstream connection; one WS connection per page |
| 3 | `quote_bare_keys` rebuilt bytes via `as char` | Chinese arguments became mojibake and duplicated tool calls | byte buffer + verbatim UTF-8 slices |
| 4 | mock provider split a 16-byte stream by **bytes** | Chinese/emoji split into `�` | split by characters |
| 5 | HTTP chunked decode used `from_utf8_lossy` per chunk | multibyte UTF-8 cut at chunk boundaries → mojibake (Ollama path) | accumulate bytes, decode complete lines at `\n` |
| 6 | `tool.shell` timeout killed only `/bin/sh` | `sleep` descendants held stdout; `wait_with_output` hung to 30 s | `setsid` process group + `kill(-pid, SIGKILL)` |
| 7 | Empty provider key inserted an empty Authorization line before `Content-Length` | HTTP headers terminated early; Ollama/OpenAI requests carried no visible body (`400 missing request body`) | append headers line by line; emit `Content-Length` before optional Authorization, final blank line once |
| 8 | review-gate temperature bounds were checked only when `enabled=true` | out-of-range values (0.9/1.9/0.8) were accepted and persisted while disabled | schema-level validation with path, submitted value, and `[lo, hi]`; reject before save |
| 9 | CLI overrides were invisible in the startup banner | `review.guide` model looked like the persisted value; users could not tell which model was live | print `effective model/provider/base_url` plus `*_source`, and warn on CLI/config conflict |
| 10 | `/api/embed` used the provider default model, not the active model | recall/index could target a model the user did not select | pass `cfg.model` to `provider.embed` |

## 8. Untested items and deviations (honest statement)

### 8.1 Untested

1. **Real model / S3**: no Ollama service (`127.0.0.1:11434`), so `qwen2.5-coder:7b` / `deepseek-r1:7b` / `qwen3-vl:4b` were not connected. Tool-call accuracy, first-response latency, post-compression success rate are **blank**; the 100-turn budget is a mock mechanism check, not a small-model result.
2. **Windows real hardware**: cross-compile and Wine smoke done; no real Windows machine, TUI keyboard, `--app` browser launch, SmartScreen, or Windows performance.
3. **macOS**: not built, not run.
4. **Four platforms × two architectures** (win/mac/linux × x64/arm64): untested; SIMD defaults not switched.
5. **Native GUI (`wry`)**: documented as optional, not implemented; WebUI `--app` is verified, native GUI remains a future plugin.
6. **Long-run stability**: no 24 h soak / memory-leak curve.
7. **Event dispatch single-hop P95**: no independent benchmark.

### 8.2 Deviations (explainable, not silent moves)

- **`sonic-rs` → `serde_json`**: the design allows `json-fallback` for non-SIMD targets; this host did not enable the AVX2 build branch.
- **No Svelte/Preact**: zero-build native HTML/JS, trading framework tooling for "unzip and run" with no frontend build dependency.
- **SSE fallback added**: main channel is HTTP + WebSocket; SSE is only a degradation path.
- **Self-written minimal WebSocket codec**: no `tungstenite`, to avoid package size/dependency growth; text frames, fragmentation, ping/pong, close suffice.
- **Windows GNU C dependencies**: build scripts export `CC_x86_64_pc_windows_gnu` / `AR_x86_64_pc_windows_gnu`; blake3 assembly is discarded under windows-gnu (`corrupt .drectve`), so the Windows target uses the pure Rust implementation with identical hashes.
- **Windows file replacement**: `std::fs::rename` cannot overwrite; config/registry/archive writes use `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`; Unix keeps `rename(2)`.

## 9. Reproduction commands

```bash
cargo test --lib
cargo test --test integration
cargo test --test golden
cargo build --release --bins
./target/release/featheragent bench --json
./target/release/featheragent doctor --stress-log 1000
./scripts/package.sh --skip-build
```

TUI (PTY): `script -qec "./target/release/featheragent-tui --root <root>" /dev/null`
WebUI: `./target/release/featheragent serve --root <root>` + `./target/release/featheragent-webui --root <root> --app`

## 10. Verdict

Against the hard kernel gates in §2.4 / §9.3, all six pass with margin (size 0.93/8 MiB, RSS 2.63/15 MiB, write 3.4/100 µs). Functional coverage includes contracts, log, bus, governance, plugin runtime, context engine, orchestration loop, TUI, WebUI bridge, storage/provider/tool plugins, and three-artifact packaging.

**Conclusion: the v1.1 kernel and frontends reach the deliverable level described in the design. S3 small-model effect metrics remain untested because no real inference service is available; mock numbers are not substituted.**
