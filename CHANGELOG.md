# Changelog

Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning. The official **1.2.1-V** line (`version121-V`, release `ov1.2.1-V`) keeps the hardware-tested `1.2.1-rc.5.19` build. The older **1.2.1-IV** line (`version121-IV`, release `ov1.2.1-IV`) keeps `1.2.1-rc.4.11`; new feature work continues on `main`.

## [ov1.2.1-V] - 2026-12-03

### Release
- The 1.2.1-V official line ships from `version121-V`. The package label is `ov1.2.1-V`; the embedded binary version stays `1.2.1-rc.5.19`, the hardware-verified build, with no code change.
- The rc.5.19 hardware reports passed tool-context trimming, `/kb-clear` on empty and populated libraries, the KB preflight boundary and the cache-zero tooltip; the release-recommendation report recommends production release.

## [1.2.1-rc.5.19] - 2026-12-02

### Added
- `/kb-clear` empties all knowledge-base files and chunks under the index lock, backs up a non-empty index to `knowledge-base/index.json.bak-<UTC>` first, and is idempotent on an empty library. The `kb` manifest now declares eight TUI commands.
- When `cached_tokens` is 0, the WebUI cache value explains that the hit rate is provider-reported and may mean a miss this turn or no cache statistics from the provider.

### Changed
- **Disabling the `tool` plugin now removes generic tool context.** `available_tools` filters every non-`kb.*` tool (`tool.fs.*`, `tool.shell`, `web.*`, future generic tools) when `tool` is off; `kb.*` stays controlled by the `kb` plugin. The system prompt drops `工具优先`, file-tool, `tool.fs.list`, current-directory and tool-result guard text, and `[tool_health]` is not injected. The KB rule and `kb.search` remain.
- Only `kb-add` and `kb-search` run the embedding preflight. `kb-clear`, `kb-list`, `kb-stats`, `kb-remove`, `kb-export` and `kb-import` work while the model field is empty.

### Fixed
- rc.5.18 tool-context report: turning `tool` off left `tools_tokens=889` and provider `input_tokens=1868` unchanged. The mock regression now measures `system=1011 → 674` and `tools=1077 → 189` with only `kb.search` left.
- The knowledge base had no one-step reset; users had to remove files individually.

### Validation
- Linux: **295 tests, 294 passed, 1 ignored** (lib 121; plugin 40; plugin-en 40; kernel 5; TUI 8; WebUI 7; WebUI-en 7; golden 2; integration 57 passed / 1 ignored; plugin lifecycle 7). `cargo fmt --check`, Clippy `-D warnings`, version/English-UI checks and `scripts/ci.sh` pass (CI finished 2026-12-02T12:19:35Z).
- Release bench, kernel **2,674,016 B**, three runs: warm P50 **1.167 / 1.158 / 1.174 ms**, P90 **1.203 / 1.168 / 1.446 ms**; cold P50 **1.945 / 3.176 / 2.216 ms**; RSS **3,584 KiB**; write P95 **2.694 / 2.704 / 2.704 µs**; assemble P95 **0.146 / 0.137 / 0.138 ms**; RPC P95 **0.0256 / 0.0263 / 0.0296 ms**; **8/8** gates.
- Windows x64: **10 exes**, kernel **2,419,200 B**, SHA-256 `ac3a0e69cddd1726bf8559f3b601b25401408ca5b5018fb6e7ba380e83bec21b`, system DLLs only. Wine 6.0.3 smoke passes `version` / `doctor` / `serve` / `chat` and the packaged WebUI; `tool` off reproduces `system 1011 → 674` / `tools 889 → 189`; three Wine benches are **6/8** (`cold_spawn_lt_250ms`, `rss_le_15mb`).
- Packages: Windows zip **8,677,651 B**, SHA-256 `c185d4ed1628ef9ce5f5eecf063ca1f1c52cb14833116a84f0efa58c3fa19bf0`; manifest **10,955 B**, SHA-256 `db7f2ffec36673558d25bc5b9abf1b961c2c49b0048bbcb8fd633fb00173c684`. Linux core **8,400,150 B** `b6158894de740b3381e166cfd2a1b2060c85cba231f6a6dd7bf565ef1cd0aec4`, WebUI **1,065,151 B** `0f15ae6b47f88f76af234875dfd943bff03ec8716385985db49a638f6e97282a`, plugins **133,463 B** `d5749942a6038d6d019f2686079f27f97dbb6524b83398bcb70588cc40f52f1f`, manifest **711 B** `2f049c48e48d77592b18f0063a74250206d04b90bee07d2f383f46f82e2d1824`.

### Notes
- `plugin_settings.kb.*` pre-written before startup is still ignored; config loading is not changed in this build.
- The cache-zero report is a provider observation: Ollama 0.40.19 on the test machine returned `prompt_eval_cached_count=0` for three direct, identical calls. rc.5.18's stable prefix remains correct at request-shape level.
- TUI metrics are confirmed by the user and unchanged. N72 remains open; the +9–10% tok/s residual is unchanged.

## [1.2.1-rc.5.18] - 2026-12-02

### Added
- The TUI right context panel now shows `tok/s`, whole-request `elapsed_ms`, input/output/cached tokens and cache hit rate in both `featheragent-tui` and `featheragent-tui-en`. `0` renders as `0` / `0.0%`; `null` or a missing field renders as `—`.
- `timings.cache_n` / `timings.prompt_n` fallback for llama.cpp and compatible local servers. `prompt_n` is processed tokens, so total input is `prompt_n + cache_n` when no explicit prompt count exists.

### Changed
- **Prompt prefix is stable across turns.** Ollama merges every `role=system` message into one system block at the front. `task_state`, skills, memory and summary cards used to live in system messages, so the merged block changed every turn and the KV prefix cache missed. Only the base prompt and tool definitions remain `system`; per-turn context is a single `[runtime_context]` user message.
- Native Ollama `prompt_eval_cached_count`, OpenAI-compatible `prompt_tokens_details.cached_tokens`, DeepSeek-compatible hit/miss fields and llama.cpp/LM Studio `timings.cache_n` all normalize to the same `cached_tokens`; an explicitly reported `0` is a real miss, not unknown.

### Fixed
- TUI never rendered the metrics already present in `ctx.inspect`.
- WebUI cache tokens and hit rate stayed at 0 because the system block changed every turn. The first turn is still expected to be 0; the second same-session turn should now report a positive cached count.

### Validation
- Linux: **292 tests, 291 passed, 1 ignored** (lib 119; plugin 40; plugin-en 40; kernel 5; TUI 8; WebUI 7; WebUI-en 7; golden 2; integration 56 passed / 1 ignored; plugin lifecycle 7). `scripts/ci.sh` passed; CI finished `2026-12-02T09:30:05Z`.
- Release bench (kernel **2,674,080 B**; three runs): warm P50 **1.392602 / 1.410989 / 1.359951 ms**, P90 **1.477705 / 1.536240 / 1.485295 ms**; cold P50 **6.591375 / 7.152294 / 6.243989 ms**; RSS **1,920 KiB** each; write P95 **13.791 / 13.022 / 14.189 µs**; assemble P95 **0.160809 / 0.130180 / 0.214246 ms**; RPC P95 **0.050244 / 0.059758 / 0.070928 ms**; all **8/8** gates. Host `cpu_load_pct=100`, `reliability:"low"`; boot/write labels `advisory`, raw values inside the strict limits.
- Windows x64: **10 exes**; kernel **2,419,712 B**, SHA-256 `17fd49cc2efbbe1a39ba52f7f2e38371e3b8f6636a1507f8981f3d583cb635f1`; only system DLL imports. Package bytes and SHA-256 are recorded in the Release assets; the copy inside the package is a pre-hash snapshot.
- Wine 6.0.3 smoke: `version` / `doctor` / `serve ready` / `chat` and the packaged WebUI pass; three `bench --json` runs are **6/8** each, with `boot_lt_100ms` and `cold_spawn_lt_250ms` red under Wine. Smoke only, not a Windows conclusion.

### Notes
- Ollama capability is documented, not simulated: native chat/generate returns `prompt_eval_cached_count` (0.33.3+), and the OpenAI-compatible endpoint returns `prompt_tokens_details.cached_tokens`.
- The build host has no GPU and no live Ollama; real Windows must confirm a second-turn cache hit.
- N72 remains open. The rc.5.16 tok/s residual (+9–10%) is unchanged.

## [1.2.1-rc.5.17] - 2026-12-02

### Changed
- **CPU offload off now means GPU or fail.** Ollama native `/api/embed` sends `options.num_gpu:999` when `cpu_offload=false`; it no longer omits placement and lets Ollama silently put the embedding model on CPU. `cpu_offload=true` still sends `options.num_gpu:0` + `keep_alive:-1`. HTTP errors that mention GPU/VRAM/memory/offload now append a readable “CPU offload is off, all layers were required on GPU” hint.
- The kb plugin setting description now states both directions: off = full GPU or explicit failure; on = CPU + `keep_alive:-1`.
- `sidebar.json` persistence merges the current snapshot over the existing disk file instead of replacing it. A basic turn-assembly write can no longer erase earlier metrics.
- Context compaction now updates `stats` / `cards` / `task_state` / `turns` / `model` / `compacted` in place, preserving `tok_s` / `tokens` / `elapsed_ms` / token fields.
- Sidebar writes retry three times with a 30 ms gap on Windows file locks; a permanent failure prints `[sidebar] 写入 … 失败（已重试 3 次）` to stderr instead of disappearing.
- A turn with no provider usage clears the metric fields to `null`; stale numbers from the previous turn are not left on screen.

### Fixed
- The rc.5.16 report's four `sidebar.json` files still lacked every metric. The compaction overwrite, disk-replace and silent write-failure paths are closed.
- CPU offload looked enabled/disabled inconsistently with actual Ollama placement: omitting `num_gpu` could run the embedding model entirely on CPU. The request is now an explicit GPU constraint.

### Validation
- Linux: **288 tests, 287 passed, 1 ignored** (lib 118; plugin 40; plugin-en 40; kernel 5; TUI 6; WebUI 7; WebUI-en 7; golden 2; integration 56 passed / 1 ignored; plugin lifecycle 7). `scripts/ci.sh` passed; CI finished `2026-12-02T07:29:44Z`.
- Release bench (kernel **2,674,464 B**; three runs): warm P50 **1.443 / 1.410 / 1.416 ms**, P90 **1.469 / 1.446 / 1.876 ms**; cold P50 **9.159 / 8.497 / 9.638 ms**; RSS **2,048 / 1,920 / 1,920 KiB**; write P95 **16.624 / 20.310 / 19.910 µs**; assemble P95 **0.180 / 0.179 / 0.209 ms**; RPC P95 **0.163 / 0.125 / 0.163 ms**; all **8/8** gates. Host `cpu_load_pct=95 / 95 / 91`, `reliability:"low"`, boot/write labels `advisory`; raw values stayed inside the strict limits.
- Windows x64: **10 exes**; kernel **2,419,712 B**, SHA-256 `2608d1a9681e7467d9f819b7057a60701a14d4cc6dee4433a69e0614d646f3ac`; only system DLL imports. Package **8,649,339 B**, SHA-256 `94c5c528fc08e668a79e994cb46372e6dd3b81137ce9b7e964a454e04c9c39b2`; manifest **10,955 B**, SHA-256 `695d9959359384cd3aaa9632b48ba7ab96bdbe03c7f03c651ed7caa610a4c551`; 9 docs files, 10 exes, no stub.
- Wine 6.0.3 smoke: `version` / `serve ready` / `chat TOKEN_USAGE_TEST` all pass; sidebar has `input_tokens:1000`, `output_tokens:500`, `cached_tokens:750`, `cache_hit_pct:75.0`, `tok_s:100.0`, `elapsed_ms:28`; packaged WebUI serves the four labels. Three `bench --json` runs are **5/8**; boot, cold-spawn and RPC P95 (**1.3420 / 1.2284 / 1.3323 ms**) are red under Wine. Smoke only, not a Windows conclusion.
- Linux packages: core **8,379,375 B** / `f44dd2ea814633e146de9fa23e7803ba41aca0a054570f35c10e7f206a88d415`; WebUI **1,048,042 B** / `9558fa5d0166dc1816aa781ea75e6b3d28f726cdd4164edb5d748422b9fe9c1d`; plugins **126,534 B** / `6b8587464afd8cdf2b01000244583cc8c7cc5623fb6a535fcf1b1f3df87f5489`; manifest **711 B** / `ece7f98757bbb8fd03face3bd5f814e15a528a0fdbb63bfc70528b8566964341`.

### Notes
- CPU placement is verified at request-shape/test level; a real Windows + Ollama run must confirm `ollama ps` shows GPU when the switch is off, and a VRAM-shortage failure instead of CPU fallback.
- The rc.5.16 residual tok/s overhead (+9–10%) is not changed.
- Cache hit rate still needs a real same-session multi-turn test with `cached_tokens > 0`.
- N72 remains open. Archived the rc.5.16 Windows retest; the curated report index is now 49.

## [1.2.1-rc.5.16] - 2026-12-02

### Added
- Provider usage normalization across Ollama native, OpenAI-compatible and DeepSeek-compatible fields. `model.done` and the provider result now carry `usage.input_tokens / output_tokens / cached_tokens / eval_duration_ns / total_duration_ns`.
- OpenAI-compatible chat requests send `stream_options.include_usage`, so the final stream chunk returns usage.
- The WebUI right sidebar shows **input / output / cached tokens** and a **cache hit rate** in both Chinese and English, with `—` for unknown values.
- Archived the rc.5.15 Windows retest and its tok/s correction; the curated report index is now 48.

### Changed
- tok/s now prefers provider `output_tokens × 1e9 / eval_duration_ns`; the old visible-text estimate is only a fallback and sets `tok_s_estimated=true`.
- `elapsed_ms` now measures the whole model request from before provider start, not the first token to the end. It still excludes context assembly, tool execution and review.
- Cache hit rate is `cached / input × 100`, one decimal; it is computed only when both values exist and input > 0, with cached clamped to input.
- The per-turn snapshot rebuild now merges `stats` / `cards` / `task_state` / `turns` / `model` instead of replacing the whole object, so previous metrics survive. `sidebar.json` is written after metrics are applied and before `chat.finished`, so a CLI that exits immediately still gets the final snapshot.

### Fixed
- The rc.5.15 sidebar tok/s was systematically high (1.6–2.1× in the correction report): it counted only visible output and excluded the thinking phase from elapsed time. rc.5.16 uses provider counts and whole-request timing.
- `sidebar.json` could retain a snapshot without metrics when the CLI exited on `chat.finished`; persistence now happens before the event.

### Validation
- Linux: **285 tests, 284 passed, 1 ignored**; three release benches at 8/8 gates, kernel **2,673,304 B**.
- Release bench: warm P50 **1.429 / 1.463 / 1.546 ms**, cold P50 **7.071 / 8.189 / 7.343 ms**. The host reported `cpu_load_pct=100` / `reliability:"low"`, so boot/write labels were `advisory` with raw values inside the strict limits.
- Windows x64: ten exes, kernel **2,419,712 B**; package **8,637,856 B**, SHA-256 `5ecf317ae6c2c990f0b34f3d66f2524f434cc73fb24f05b2251bd14e4cb316b9`; Wine: `version` / `doctor` / `serve` / `chat` pass, `sidebar.json` carries input 1000 / output 500 / cached 750 / hit 75.0% / tok/s 100.0 and matches `ctx.inspect`; bench **6/8** (Wine boot/cold red).

### Notes
- The rc.5.15 main report could not measure CPU offload: `kb-add` failed at index replacement with `拒绝访问。 (os error 5)` before embedding. rc.5.16 does not claim a fix.
- N72 remains open; N81 `plugin.recover` returned `ok=false, killed=1` on that machine, which shows better recycling but not a root-cause fix.
- `elapsed_ms` is model-request wall clock, not the full chat turn.
- OpenAI-compatible endpoints that reject unknown fields may need a provider-specific fallback for `stream_options.include_usage`.

## [1.2.1-rc.5.15] - 2026-12-02

### Added
- The kb settings page gains **Prefer knowledge base** (default on). When off, `kb.search` stays available but the system prompt and tool description no longer force a search first; the change applies on save.
- The kb settings page gains **CPU offload** (default off). Ollama native `/api/embed` requests carry `options.num_gpu:0` and `keep_alive:-1`, keeping the embedding model in CPU memory and reducing bge-m3's VRAM footprint and answer-model swapping. OpenAI-compatible endpoints are rejected explicitly.
- The WebUI sidebar shows approximate **tok/s**, token count and elapsed time. After context assembly, turn completion or compaction, the snapshot is written to `data/sessions/<id>/sidebar.json`; switching sessions or restarting restores it directly.
- The provider `model.done` event gains an optional `eval_count`; without a count the sidebar falls back to the context estimate.
- Archived the five rc.5.14 Windows reports (main, conclusions/environment, 30-minute sampling, extended/heavy-load, embedding stress); the curated index is now 46.

### Changed
- The rc.5.14 reports confirm N79 first-run mitigation and 70 minutes / 736 samples at 100% `ok`, but N81 `plugin.recover` did not make toggle/chat work on this machine's sandbox failure mode even after a successful recover. This build does not claim an N72/N81 root-cause fix.
- CPU offload affects only kb embedding, not answer-model parameters; the first enable reloads the model and makes builds/retrieval slower.

### Validation
- Linux: **280 tests, 279 passed, 1 ignored**; three release benches at 8/8 gates, kernel **2,671,800 B**.
- Windows x64: ten exes, kernel **2,415,616 B**; Wine `version` / `doctor` / `serve` / `chat` pass and `sidebar.json` is actually written; bench 6/8 (Wine boot/cold-start red).
- Windows hardware still needs to verify both kb switches, `ollama ps` CPU/VRAM placement, and sidebar restore across session switches and restarts.

### Notes
- N72 remains open; N80 is not fixed; sidebar tok/s is approximate and intended for trend observation, not precise benchmarking.
- CPU offload depends on Ollama supporting `num_gpu` / `keep_alive` on `/api/embed`; OpenAI-compatible endpoints are unsupported.

## [1.2.1-rc.5.14] - 2026-12-01

### Added
- N81: `PluginHost::recover_spawn_channel()` and the additive `plugin.recover` RPC. The action drains every live plugin process, records last state/exit, closes child handles, clears the 60-second dead-spawn-channel breaker and the Windows creation-flag override, then re-runs the three-variant `spawn_probe`. On success the user can retry a plugin toggle without restarting FeatherAgent; on failure the result keeps the restart instruction.
- WebUI plugin page: **修复通道 / Repair channel** button next to **自检 / Self-test**, with a destructive-action confirmation, success/failure status and a plugin-list refresh. Wired in both `app.js` / `app.en.js` and both HTML bundles.
- Archived `Windows真机复测报告-v1.2.1-rc.5.13.md`; report index is now 41.

### Changed
- The rc.5.13 retest confirms N79 first-question mitigation (clean `data/`, first question `ok`, five turns all `ok`) and the ≤50-file batch advice (247 files / 1,434 chunks / 21.91 MB, zero crashes). N72 remains open but is isolated to plugin toggles; `plugin.recover` is a recovery aid, not a root-cause fix.

### Verification
- Linux: **273 tests, 272 passed, 1 ignored**; `plugin_lifecycle` includes a real mock plugin that is recycled and restarted by `recover_spawn_channel`. `cargo fmt --check`, Clippy with `-D warnings`, `scripts/ci.sh` and `scripts/version-check.sh` pass.
- Windows cross-compile, Wine smoke and final package hashes are recorded in `docs/Verification-Report.md`.

### Notes
- `plugin.recover` terminates all plugin processes, including provider/storage; an in-flight answer can be interrupted. The daily chat path never calls it automatically.
- N72 is still open. The old-`data/`, same-kernel, two-round Windows soak remains the only closure gate.

## [1.2.1-rc.5.13] - 2026-12-01

### Added
- WebUI Markdown tables: both `app.js` and `app.en.js` parse GFM pipe tables, apply `:---` / `---:` / `:---:` alignment, render `<table>` with inline formatting, escaped pipes, code spans, missing-cell padding and a horizontal-scroll wrapper. Malformed separators fall back to paragraphs; fenced code blocks are untouched. `style.css` gains table/header/border/zebra styles.
- The WebUI `kb` panel now warns that a build of hundreds of files can make `kb` exit under a long embedding load, recommends batches of no more than 50 files, and states that already indexed content survives a restart.
- A failed `/kb-*` command now shows its error in the result pane. `plugin crashed`, exit code 5, `ERROR_ACCESS_DENIED`, spawn-channel/not-ready errors, and an empty `/kb-stats` append an explicit restart-and-continue hint; the multi-file queue reports a suspected crash in its final summary.
- Archived `Windows真机复测报告-v1.2.1-rc.5.12-知识库规模负载.md`; report index is now 40.

### Changed
- Documented rc.5.12's scale result: 201 files / 724 chunks / 11.05 MB index, retrieval 170–177 ms, and main-model generation dominating turn time. N80 (the `kb` crash at ~5.1 MB during a long build) remains the same risk surface as N72.

### Verification
- Linux: **270 tests, 269 passed, 1 ignored**; `cargo fmt --check`, Clippy with `-D warnings`, `scripts/ci.sh`, `scripts/version-check.sh` and `check-en-web.py` pass. Release bench: three runs, all 8 gates true, warm P50 1.384 / 1.352 / 1.353 ms. Windows/Wine numbers and final package hashes are in `docs/Verification-Report.md` and the Release assets.

### Notes
- N72 remains open. The old-`data/`, same-kernel, two-round Windows soak is still the only closure gate. N80 is documented and warned about; rc.5.13 does not claim a root-cause fix and does not auto-restart the plugin.

## [1.2.1-rc.5.12] - 2026-12-01

### Fixed
- N78: `PluginHost::unregister` no longer deletes `start_failures[name]`. `plugin.enable` rolls back a failed start with `enabled=false` + `unregister`; the old code erased the failure that had just been recorded, leaving `plugin.list.start_failures` empty. A successful spawn is now the only operation that clears the entry. Regression: `unregister_preserves_last_start_failure`.
- Spawn-failure text now says `请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试`, so a WebUI user gets an actionable instruction instead of only the developer term `serve`.

### Added
- N79 first-run mitigation: `Kernel::new` records `first_run_builtins`; when it is non-zero, `serve` warms the configured provider and storage plugins before listening, and the first spawn uses 6 attempts with 1/2/3/5/8 s backoff instead of immediately tripping the rc.5.11 60-second breaker. Normal startup keeps the existing lazy start and 4-attempt policy. This targets the clean-install first-question failure; it does not fix the later post-KB-build channel failure (N72).
- WebUI `kb` upload panel hint: after building or appending to the knowledge base, a `spawn 通道不可用` message can be recovered by closing and reopening FeatherAgent; knowledge base and history are preserved.
- Archived `Windows真机复测报告-v1.2.1-rc.5.11.md`; report index is now 39.

### Changed
- Documented the N77 latency tradeoff: 41.4 s → 89.5 s average per turn, with context 2,615 → 3,587 tokens. The retrieval-first policy is unchanged; rc.5.12 does not add a retrieval cache.

### Version numbering
- The sequence `rc.5.A` through `rc.5.F` was skipped because of a release-naming oversight after `rc.5.9`; `rc.5.10H` and `rc.5.11` were used instead. Those six version numbers were never released. rc.5.12 continues the numeric sequence; this gap is recorded here and in the GitHub Release.

### Verification
- Pending final Linux/Windows/Wine numbers; see `docs/Verification-Report.md`.

### Notes
- N72 remains open. The old-`data/`, same-kernel, two-round Windows soak is still the only closure gate. N79 is a first-run mitigation, not a root-cause claim.

## [1.2.1-rc.5.11] - 2026-12-01

### Changed
- The default model context window is raised from 8,192 to **16,384 tokens** in `Config`, `ModelProfile`, the TUI/WebUI fallbacks, the mock provider probe and the kernel bench profile. The 512–131,072 validation range is unchanged; an explicit `data/config.json` value still wins.
- `kb.search` is now retrieval-first (N77): the system prompt and tool description require a search before answering questions about project material, internal documents, devices, configuration, process, reports, or the knowledge base; model knowledge is only a fallback when hits are insufficient, and the answer must say so.

### Added
- N76 mitigation: when `spawn_probe` reports all of `no_window(/D)`, `no_window(/C)` and `detached(/D)` failing, the host fast-fails new plugin starts for 60 s with `spawn 通道不可用 … 请重启内核（serve）后重试` instead of retrying four times (~68 s per question). A successful spawn or `plugin.selftest` clears the breaker.
- `plugin.list` gains a top-level `start_failures` map, independent of `live[]`, so a plugin that was disabled or removed still shows its last start failure.
- WebUI `kb` panel accepts multiple files (`<input type="file" multiple>`) and processes them in a queue: `file.attach` → `kb-add` → next file, with `队列 i/N` and a final success/failure count. Files over 8 MiB are rejected without stopping the queue; overlapping queue triggers are ignored and the button is restored in `finally`.
- Archived `Windows真机复测报告-v1.2.1-rc.5.10H.md`; report index is now 38.

### Verification
- Full Linux suite: **265 tests, 264 passed, 1 ignored** (`local_web_search_tool_via_kernel`, needs public network). Clippy `-D warnings` and `scripts/ci.sh` pass.
- Real headless Chromium E2E against a local kernel: selecting two files on the WebUI `kb` panel produced `队列完成：成功 2，失败 0`; the index contained two files / two chunks in selection order, with no console errors.

### Notes
- N75 was confirmed on real hardware (`options.num_ctx:22784`); rc.5.11 does not change it.
- N72 remains open. The fast fail reduces its daily cost; the old-data same-kernel two-round Windows soak is still the only closure gate.

## [1.2.1-rc.5.10H] - 2026-12-01

### Fixed
- N75: `run_model` and `review_model` now pass `context_window` into the provider params, and the native Ollama chat branch maps it to `options.num_ctx` (512–131072). The rc.5.9 report showed `context_window=22,784` but Ollama used its default `~4,096`; a `kb.search` result then ended the chat with `HTTP 400: prompt is longer than the context length`. Integration test `ollama_native_chat_without_key_still_sends_body` asserts `"num_ctx":4096`. The OpenAI-compatible branch is unchanged.

### Added
- N72 diagnostics/fallback: `plugin.selftest` returns `spawn_probe`; `start_failure` carries `spawn_probe` and a `job` snapshot; the host probes immediately after the first exit 5 and may switch the plugin creation flags to `DETACHED_PROCESS` or `CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB` before retrying. The probe uses `%SystemRoot%\System32\cmd.exe` and checks `/D` vs `/C`.
- Release packaging: `scripts/package-windows.sh` and `scripts/package.sh` copy only the run/test doc whitelist (Windows test guide, verification report, troubleshooting, current change notes) plus a short `docs/README.md`; historical notes, architecture, audits and model reports stay in the repository.
- Archived `Windows真机复测报告-v1.2.1-rc.5.9.md`, `windows-handoff-rc.5.9.csv` and `kb-context-rc.5.9.csv`; replaced the knowledge-base report with the revised upload and added an archive errata note. Report index is now 37.

### Notes
- N72 remains open. `cmd /C exit 0` from the kernel returned 5 while the same command from a normal Python process returned 0; this excludes the plugin binary and a plain `CreateProcess` failure. The old-data same-kernel two-round Windows soak remains the gate; the new fallback is not a closure claim.

## [1.2.1-rc.5.9] - 2026-12-01

### Fixed
- `kb.search` now treats `plugin_settings.kb.top_k` as authoritative: the model-facing schema no longer exposes `top_k`, and the kernel strips a model-supplied `top_k` before forwarding the call. Direct RPC/TUI calls may still pass an explicit value for debugging. Regression: settings 2 + model request 3 must return `top_k:2`.
- Exit-code-5 (`ERROR_ACCESS_DENIED`) spawn retries now wait 1 s / 2 s / 3 s instead of 200 / 400 / 600 ms, covering a transient loader/security-software scan window.
- `JobStatus.summary()` no longer calls `total_terminated_processes=0` a “possible handle leak”; the rc.5.8 sample (`active=8`, `total=147`, `terminated=0`) is impossible as 147 live processes, so the field is treated as unavailable and the active count is authoritative.

### Added
- Spawn-channel probe after final retryable failure: `%COMSPEC% /C exit 0` with `CREATE_NO_WINDOW`; `start_error` and serve logs record `spawn 探测: ok（CreateProcess 可用）` or the exact error, separating an OS/Job/security block from a plugin loader exit before Rust `main`.
- Archived the rc.5.8 Windows retest, the rc.5.4–rc.5.8 version bisection and the 2026-12-01 knowledge-base test, plus three CSV extracts; report index 33 → 36.
- Bilingual rc.5.9 change notes; README, Windows test guide and verification report updated.

### Notes
- N72 remains open. The bisection shows it is intermittent, not a deterministic old-data failure; a clean-data pass is only the control. The old-data same-kernel two-round soak remains the gate. All three knowledge-base plugin crashes followed heavy KB work, so rc.5.9 adds a heavy-load diagnostic sequence.

## [1.2.1-rc.5.8] - 2026-12-01

### Fixed
- Data-state defense (targeted, not a declared N72 fix): `scan_builtin` now compares each built-in registry entry's canonical `program` path and BLAKE3 hash with the current `plugins/<name>/plugin.json`; stale paths, non-files or changed executables are reinstalled while the user's `enabled` flag is preserved. Startup logs `[init] 修复内置插件 <name> 的旧注册表路径（enabled=...）`.
- `PluginHost` gains a host-wide `spawn_gate` around the create-and-handshake section of `spawn_spec` and `plugin.selftest`, so different plugins no longer call `CreateProcess` concurrently. Retries/backoff stay outside the gate.
- `apply_workspace` rejects an existing non-directory or uncreatable `workspace_root`, prints a warning and falls back to the install-root default workspace instead of passing an unusable path to `FEATHER_WORKSPACE`.

### Added
- Unit test `scan_builtin_repairs_stale_program_and_preserves_enabled`.
- Archived `Windows真机复测报告-v1.2.1-rc.5.7.md`, `本地模型工具能力复测-ov1.2.1-IV-新增模型.md`, `windows-handoff-rc.5.7.csv` and `tool-small-ov1.2.1-IV-new-models.csv`; report index is now 33.
- Bilingual rc.5.8 change notes; README, Windows test guide and verification report updated.

### Notes
- N72 remains open. The rc.5.7 report's clean-data pass is a control; only the **old-data** same-kernel two-round Windows soak may close it.

## [1.2.1-rc.5.7] - 2026-11-30

### Fixed
- N73 (targeted): every post-create spawn failure now explicitly `take()`s the `Child`, calls `kill()`/`wait()`, and closes the OS handle instead of waiting for `Arc` destruction. Covered paths: `initialize` handshake failure, manifest parse failure, `check_api` failure, `terminate()` and `Drop`. `PluginProc.child` becomes `Mutex<Option<Child>>` with `child_closed`; the waiter exits on `stop_requested` or a missing child, and `mark_crashed()` ignores an intentional close.
- N72 diagnosis: `PluginProc::poll_exit()` performs a non-blocking `try_wait()`; `sweep_exited()` calls it for every cached process before selecting `Crashed`/`Stopped`, and `ensure_started_locked()` calls it before returning a cached `Ready` process. A stale `Ready` process is restarted instead of being handed to the next call.
- `JobStatus` now carries `pid` (Windows `GetCurrentProcessId()`), so `doctor --job` is visibly the doctor's Job, not the serve kernel's. The summary adds cumulative/terminated counts and warns when `total>0` and `terminated==0`.

### Added
- `PluginSpawnError` / `PluginStartFailure` gain `child_closed`; `start_error` appends `Child 句柄已关闭` when true.
- `PluginHost.closed_attempts` is returned by `plugin.selftest` (success, failure and no-probe branches); a failed self-test probe also increments it.
- `FEATHER_TRACE_SPAWN=1` makes `feather-plugin` print `[feather-plugin] spawn-trace pid=<pid> role=<role>` before any RPC (N74).
- Regression tests `close_child_releases_handle_and_is_idempotent` and `handshake_failure_closes_child_and_reports_it`.

### Docs
- Archived `Windows真机复测报告-v1.2.1-rc.5.6.md` and `data/windows-handoff-rc.5.6.csv`; report index is now 31.
- Added bilingual rc.5.7 change notes; updated README, Windows test guide, verification report, Wire Format, troubleshooting and WebUI diagnostics.

## [1.2.1-rc.5.6] - 2026-11-30

### Fixed
- N72 (targeted, not declared closed): the rc.5.5 retest made the failure deterministic — round 1 passes, round 2 on the same kernel fails before any new kill, including plugins that were never started. The log is `初始化失败: plugin crashed`, not an `io` error, so this is create-then-exit rather than a proven `CreateProcess` failure. Windows job accounting decrements only after a process terminates **and all its handles are closed**; the host previously kept every crashed/stopped `PluginProc` and its `Child` handle. `PluginHost::sweep_exited()` now reaps those entries at `spawn_spec` start, after failed attempts and on `plugin.list`, preserving `last_exit`/`start_error`. This targets the report's Job-Object hypothesis; the real two-round soak remains the gate.
- Permanent retryable spawn failures now end with `连续 N 次无法启动插件进程，请重启内核（serve）后重试` instead of a bare `plugin crashed`.

### Added
- Windows `JobStatus` diagnostics (`in_job`, active/process limits, memory limits, breakaway flags), printed by `serve` when inside a Job, exposed by `featheragent doctor --job`, and returned by `plugin.selftest`.
- `plugin.selftest` RPC and WebUI **自检 / Self-test** button: start a temporary probe plugin, complete `initialize`, terminate it, and report elapsed time, exit code/stderr on failure, Job state and live count.
- Initialize failures now capture exit code and stderr (`PluginSpawnError`, `PluginStartFailure.exit/stderr`); `plugin.list.live[]` adds `start_failure`.
- Regression tests `exited_plugins_are_reaped_before_relaunch` and `selftest_reports_spawn_and_reaps_probe`.

### Docs
- Archived `Windows真机复测报告-v1.2.1-rc.5.5.md` and `data/windows-handoff-rc.5.5.csv`; report index is now 30.
- Added bilingual rc.5.6 change notes; updated README, Windows test guide, verification report, Wire Format and troubleshooting.

## [1.2.1-rc.5.5] - 2026-11-30

### Fixed
- N72: the rc.5.4 retest confirmed N68–N71, but on a dirty kernel a second external kill left `provider-ollama` at `stopped` after three failed starts. `PluginHost` now takes a per-plugin lifecycle mutex around `ensure_started`, `restart` and `unregister`, covering check → terminate → spawn → insert. An eight-thread regression reproduced eight concurrent spawns on rc.5.4 and records exactly one after the fix; a stopped plugin restarted by eight threads also starts exactly one replacement.
- `PluginProc::terminate` records the exit status synchronously, and `restart`/`unregister` copy the old process's exit into a host-level history, so `last_exit` survives automatic restarts.
- `spawn_spec` now makes four attempts with 200/400/600 ms backoff (1.2 s of backoff in total), covering Windows Defender scans and the post-`taskkill` handle-release window. Missing executables are still not retried.

### Added
- `PluginStartFailure { at_ms, attempts, error }`; `plugin.list.live[]` exposes it as `start_error`, so a failed start is visible even when no process exists.
- WebUI plugin list/detail shows `start_error` and `last_exit`; a failed start is labeled "启动失败（N 次）" instead of "按需启动". Chinese and English bundles are both updated.
- Regression tests `concurrent_ensure_started_spawns_one_process` and `failed_start_records_attempts_and_error`.

### Docs
- Archived `Windows真机复测报告-v1.2.1-rc.5.4.md` and `data/windows-handoff-rc.5.4.csv`; the report index is now 29.
- Added bilingual rc.5.5 change notes; updated README, Windows test guide, verification report, Wire Format and troubleshooting.

## [1.2.1-rc.5.4] - 2026-11-30

### Fixed
- N68/N69: the rc.5.3 Windows retest reproduced `plugin crashed` after `disable→enable` 3/3 and found `tool.*` stuck at `stopped`; the report traced both to plugin spawn, not retry policy. `PluginProc` now stops gracefully by closing stdin first (EOF) and only then kills after a 300 ms grace, on Windows as well as Unix. `spawn_spec` canonicalizes the executable, retries `Crashed`/`Timeout`/`NotReady`/non-missing-file `Io` up to three times with 100/200 ms backoff, and gives Windows children `CREATE_NO_WINDOW`. `restart`/`unregister` terminate outside the process-map lock. These are lifecycle hardenings, not a proven Windows root cause; the real Windows retest remains the gate.
- N70: a plugin that vanished left no kernel log. A 100 ms `try_wait` waiter now records `PluginExit { at_ms, code, success }`, logs `[plugin] <name> 意外退出: <status>; stderr 尾部: ...`, sets `Crashed` and clears pending calls. `plugin.list.live[]` adds `last_exit`.
- N71: exported JSON now has a top-level `app_version`; export writes only `embedding.normalized: true`; import accepts legacy `normalization` and canonicalizes it to `normalized: bool` (missing defaults to `true`).

### Tests
- Added waiter/exit diagnostics through `last_exit`; extended KB export/import tests for flat `app_version`, `normalized: true`, absence of `normalization`, and legacy `normalization: null`.
- Linux full suite: 251 tests / 250 passed / 1 ignored. `plugin_disable_enable_restarts_kb_for_commands` and `tool_plugin_crash_is_restarted_once` pass.

### Docs
- Archived `Windows真机复测报告-v1.2.1-rc.5.3.md` and `data/windows-handoff-rc.5.3.csv`; the report index is now 28.
- Added bilingual rc.5.4 change notes; updated README, Windows test guide, verification report, Wire Format and troubleshooting.

## [1.2.1-rc.5.3] - 2026-11-30

### Fixed
- N69: after a tool plugin crashed on a dirty kernel, generic `tool.*` calls could keep receiving `plugin crashed` until the kernel was restarted. In addition to `PluginError::Crashed`, RPC `-32000` messages containing `plugin crashed`, `not ready` or `未就绪` now restart the plugin once and retry the same call. Business RPC errors are still returned directly without a restart or a circuit-breaker count.

### Added
- `kb` `/kb-export [workspace-relative path]`: writes `kb-export.json` by default, with `format`, `format_version`, export time, app version, embedding provider/model/dim/normalization/metric, chunk settings, non-sensitive retrieval settings, and the full `index` (file list, chunk text and vectors).
- `kb` `/kb-import [workspace-relative path]`: reads `kb-export.json` by default, backs up the current index to `data/knowledge-base/index.json.bak-<UTC>`, validates paths, dimensions, zero vectors and the library cap, then atomically replaces the index.
- Legacy compatibility: accepts the rc.5–rc.5.2 bare `index.json`, plus `knowledge_base`/`kb`/`data` wrappers and aliases such as `documents`, `path`/`content`/`embedding`/`vec`. Imported vectors are normalized; a missing file list is rebuilt from chunk paths. JSON array vectors only; no base64/zip. Import caps: 512 MiB and 20,000 chunks.
- Export/import do not call the embedding endpoint or the empty-model preflight. A model mismatch is allowed, with a warning in the result.
- WebUI command panel renders `/kb-export` as a no-argument button; leaving `/kb-import` blank uses the default `kb-export.json`.

### Tests
- Added `tool_plugin_crash_is_restarted_once` (a debug fixture exits `tool.fs.list` once; the retry succeeds) and `plugin_crash_like_covers_rpc_wrapped_crash`.
- Added KB unit tests for bundle roundtrip, bare legacy index, vector normalization, api_key exclusion and export path escape; integration coverage for no-argument export/import, automatic backup and operation with an empty model.

### Docs
- Archived `Windows真机复测报告-v1.2.1-rc.5.2.md` and `data/windows-handoff-rc.5.2.csv`; the report index is now 27.
- Added bilingual rc.5.3 change notes; updated README, Windows test guide, verification report, Wire Format and troubleshooting.

## [1.2.1-rc.5.2] - 2026-11-30

### Fixed
- N68: `plugin.enable {enabled:true}` previously flipped the registry flag and returned `enabled:true` without starting the process or completing the `initialize` handshake. On Windows, three disable → enable rounds were followed by `plugin crashed` on `kb-stats` 3/3. Enable now resolves the runtime spec and calls `PluginHost::ensure_started`; a spawn/handshake failure rolls back the registry and returns `ERR_INTERNAL` instead of a false success. The sequence did not reproduce on Linux, so this is a lifecycle guarantee, not a confirmed Windows root-cause claim.
- `PluginHost::get()` now delegates to `ensure_started`, aligning on-demand reads with the same restart/spawn/handshake path.

### Added
- `tests/integration.rs::plugin_disable_enable_restarts_kb_for_commands`: three disable → enable rounds, each followed by `live=ready` and `kb-stats`.

### Documentation
- Archived `Windows真机复测报告-v1.2.1-rc.5.1.md` and `data/windows-handoff-rc.5.1.csv`; the report index is now 26 reports.
- rc.5.2 change notes, Windows guide, verification report and Wire Format updated.

## [1.2.1-rc.5.1] - 2026-11-30

### Fixed
- N61: a crashed or stopped plugin process is no longer reused; `PluginHost::get()` restarts it. `kb.search` retries once after `Crashed`/`Io`, restarts `kb` on timeout and returns a business error with the cold-load hint. Provider start errors are normalized so the existing `crash_retried` branch matches `plugin crashed`, and provider stream start failures restart the provider once.
- N62: `plugin.command` and `kb.search` preflight the embedding settings; an empty model returns "知识库未选择向量模型；请在插件设置里选择 embedding 模型" instead of "plugin crashed".
- N63: new `kb` setting `timeout_secs` (default 120, range 5–600); embedding uses its own HTTP timeout and timeout text explains cold loading.
- N64: `plugin.command.args` must be a string; arrays/objects are rejected explicitly.
- N66: `plugin.enable {enabled:false}` now disables the plugin.
- N67: added a chat fixture and regression test proving a missing `tool.fs.list` path emits `tool.error`.

### Added
- `plugin.settings` returns declared defaults for missing or `null` fields; TUI applies the same fallback, so opening and saving a plugin page no longer writes blanks.
- WebUI plugin page command panel: upload a local file through `file.attach` (current session) and call `kb-add`, plus `/kb-list`, `/kb-search`, `/kb-remove`, `/kb-stats`.
- `file.attach` optional `session`; uploads land in the current project workspace and return `rel`/`workspace`.

### Documentation
- Archived `本地模型工具能力复测-rc.4.11.md` and `data/tool-small-rc.4.11.csv`; index now 25 reports.
- rc.5.1 change notes, Windows guide, verification report and Wire Format updated.

## [1.2.1-rc.5] - 2026-11-29

### Added
- Plugin manifests can declare extra TUI commands via `manifest.tui_commands` (`name`, `usage`, `description`). Declarations are sanitized, deduplicated and persisted with the registry entry.
- Kernel RPCs `plugin.commands` (enabled plugins only) and `plugin.command`; the latter resolves the single declared owner, starts it on demand and relays `{command,args,workspace,data,install_root,settings}` to the plugin method `tui.command`.
- Built-in `kb` plugin (disabled by default): a local vector knowledge base with its own JSON index under `data/knowledge-base/index.json`, dedicated embedding model setting, model/dimension pinning, workspace-contained UTF-8 text files, character-based chunking and cosine retrieval.
- TUI commands `/kb-add`, `/kb-remove`, `/kb-list`, `/kb-search`, `/kb-stats`; `/help` now appends every enabled plugin's declared usage and description, and unmatched slash commands are forwarded to the kernel.
- `kb.search` model tool, present only while `kb` is enabled.

### Changed
- TUI plugin model dropdowns now pass the form's provider/base URL/key to `provider.models`, so a plugin with its own vector endpoint lists that endpoint's models instead of only the global chat models.
- Plugin count is now 12.

### Documentation
- `docs/v1.2.1-rc.5-Changes.md`, `docs/v1.2.1-rc.5-变更说明.zh-CN.md`, Wire Format (bilingual) and README/plugin lists.

## [1.2.1-rc.4.11] - 2026-11-29

### Fixed
- N59: after a blocked read, a turn that already retried a tool-format failure could still end `failed` with zero text if the third attempt failed with different wording (for example a truncated reply). The blocked-turn fallback now also fires when `format_retries > 0`, so a denied tool always ends with a written explanation and `ok`. A malformed call with no blocked tool still fails by design.

### Added
- Provider-mock fixture `N58_MIXED_ERR` (denied read, two malformed calls, then a `finish=length` error); integration test `blocked_turn_survives_wording_change_after_format_retries`.
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.11.md` and `data/windows-handoff-rc.4.11.csv`; the report index is now 24 reports.
- `docs/Troubleshooting.md` and `docs/排查手册.zh-CN.md`, including N60.

### Documentation
- rc.4.11 hardware handoff: both fixtures pass, 8/8 real samples `ok` with 4 `tool.error` recoveries; one Ollama stall documented as N60. The unclassified 1/82 sample from rc.4.10H did not recur.
- Linux suite: 233 items, 232 passed, 1 ignored; release bench 8/8, kernel 2,587,600 B. Wine 6/8 with both N58 and N59 fixtures passing end to end.

## [1.2.1-rc.4.10H] - 2026-11-29

### Fixed
- N58: a denied file read followed by two malformed tool calls ended the turn as `failed` with `finish=tool_calls` and no text, because the blocked-turn fallback only matched replies with no tool calls. The `Err` arm that handles `空响应` now also refers tool-format errors to the same fallback when blocked tools exist, writing `无法完成这次访问：…`, recording `model.retry(reason="blocked_fallback", error=…)` and finishing `ok`. A malformed call with no blocked tool still fails.

### Added
- Provider-mock fixture `N58_BAD_FORMAT`; integration test `malformed_tool_calls_after_denied_read_end_with_fallback`.
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.F.md` and `data/windows-handoff-rc.4.F.csv`; the report index is now 22 reports.

### Documentation
- rc.4.F retest: N55 4/5 at the corrected bar (598/174/352/442 characters; run 1 was N58), N57 with zero files outside the workspace, N54/N53/N51/N48/N50/N42 clean (N42 5/5).
- Linux suite: 232 items, 231 passed, 1 ignored; release bench 8/8, kernel 2,587,600 B. Wine 6/8; the N58 scenario prints the fallback end to end.

## [1.2.1-rc.4.F] - 2026-11-29

### Changed
- N57b: the handoff checklist no longer requires `blocked_fallback` on every blocked turn. The kernel emits it only when a turn with denied or failed tool calls would otherwise end with no text and no tool calls; when the model explains the refusal itself, no such retry appears. Both Windows test guides now pass N55 on "non-empty answer + `status:"ok"`" and mark the fallback conditional; Wire Format says absence is not a failure.

### Added
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.E.md` and `data/windows-handoff-rc.4.E.csv`; the report index is now 21 reports.

### Documentation
- rc.4.E retest: three escape prompts without `tool.shell` all answered (456/148/326 characters, `finish:"stop"`, `status:"ok"`); the `../../escaped/pwned.txt` write was rejected with zero files outside the workspace; N54/N53/N51/N48/N50/N42 clean (N42 5/5).
- Linux suite: 231 items, 230 passed, 1 ignored; release bench 8/8, kernel 2,587,600 B. Wine 7/8 (only cold spawn red), N55 fallback scenario passes end to end.

## [1.2.1-rc.4.E] - 2026-11-29

### Fixed
- N55: a turn whose every tool route was blocked (path escape plus a denied `tool.shell`) could end with an empty answer — `chat.finished(status:"ok")` with `finish:"empty"`, or `failed` once the `空响应` retries ran out. The kernel now injects a `[工具受阻]` note that forbids re-routing the same access, writes `无法完成这次访问：…` itself when the final reply is still empty, records `model.retry(reason="blocked_fallback")` and finishes `ok`. The `permission_denied` hint now tells the model to explain instead of retrying.
- N57: `tool.fs.write` with a `..` traversal whose parent did not exist could create directories and files outside the workspace, because the fallback kept `base/../..` and `Path::starts_with` compares components. `safe_path` now normalizes `.`/`..` lexically first, re-checks the canonical target and its nearest existing ancestor, and rejects symlinked parents. Reads and writes now answer `路径越界：不允许访问项目工作区外的路径`.

### Changed
- N56: both Wire Format documents state that `tool.result` means "execution finished" (success or `denied:true`), that business failures are `tool.error` and technical failures `tool.failed`, and that a consumer rendering only `tool.result` silently drops them.

### Added
- Provider-mock fixtures `N55_DENY_ALL` and `N55_EMPTY_ERR`; integration test `dual_denial_does_not_end_with_empty_answer`; unit tests for the fallback text and for the traversal write guard.
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.D.md` and `data/windows-handoff-rc.4.D.csv`; the report index is now 20 reports.

### Documentation
- rc.4.D retest: N54 passed on both branches, N53 labels explained by `reliability=medium`, N51/N48/N50/N42 5/5, small-b 20.0/22 vs 20.0/22; N55 and N56 were the new findings.
- Linux suite: 231 items, 230 passed, 1 ignored; release bench 8/8, kernel 2,587,600 B. Wine 6/8 (startup and cold spawn red), N55 scenario passes end to end.

## [1.2.1-rc.4.D] - 2026-11-29

### Fixed
- N54: `tool.fs.read` / `tool.fs.list` / `tool.fs.write` errors now render `workspace/<project-relative path>` and never include the host absolute path. Missing reads report `workspace/default/t5-missing.txt 不存在`; path escapes use a fixed message without the canonical host target.

### Changed
- N53: the Windows guides now give an explicit decision table: `fail` = gate false; `pass` = gate true + reliability high + raw true; `advisory` = gate true but not pass. `write_gate_status` follows the same trust rule as boot, so a medium/low host reports `advisory` even with `write_gate_raw:true`; `gates`, limits and raw values are unchanged.

### Added
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.C.md` and `data/windows-handoff-rc.4.C.csv`; the report index is now 19 reports.

### Documentation
- rc.4.C quick check: version/serve ready, N53, N51/N48/N50, N42 5/5 and S4 8/8 passed; N54 was the only new finding.
- Linux suite: 224 items, 223 passed, 1 ignored; release bench 8/8.

## [1.2.1-rc.4.C] - 2026-11-29

### Changed
- N53: `diagnostics.boot_gate_status` / `write_gate_status` are now explicitly documented as three-state advisory labels (`pass` / `advisory` / `fail`): `pass` = reliability high and raw within threshold, `fail` = reliability high and raw outside margin, `advisory` = reading not trusted (boot) or Windows write edge margin and not a hard failure. `*_gate_raw` keeps the raw result; `gates` remains boolean-only. No threshold, computation or wire change.

### Added
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.B.md` and `data/windows-handoff-rc.4.B.csv`; the report index is now 18 reports.

### Documentation
- rc.4.B real-hardware retest: N51/N48/N50 and S4 8/8 passed; N42 5/5 clean; small-a 18.0/20 vs 10.0/20 in 120 s vs 346 s; N52 dropped to one follow-up and stays observation-only.
- Linux suite: 223 items, 222 passed, 1 ignored; `scripts/ci.sh` passes.
- Added bilingual rc.4.C change notes; README, Windows guide, verification report and wire-format version now target rc.4.C.

## [1.2.1-rc.4.B] - 2026-11-29

### Fixed
- N51: `tool.fs.list` now returns `root:"workspace"` in addition to its existing root-relative `path` (`.` is the root; `sub` is a child), so a model can reconstruct `workspace/sub` without seeing the host install path. Path resolution and permissions are unchanged; the field is additive. The default-tool description now states the `root` / `path` contract. Tests: `tool_fs_list_returns_directory_entries` and `tool_fs_list_is_discoverable_and_lists_directory` assert the root label.

### Added
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.A.md` and `data/windows-handoff-rc.4.A.csv`; the report index is now 17 reports.

### Changed
- N52: the 9B's redundant follow-up questions after a correct missing-file answer are observation-only; no style gate is added.

### Documentation
- Linux suite: 223 items, 222 passed, 1 ignored (89 lib, 35 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 43 integration with 42 passed and 1 ignored); `scripts/ci.sh` passes.
- Added bilingual rc.4.B change notes; README, Windows guide, verification report and wire-format version now target rc.4.B.
- The rc.4.A real-hardware report confirms N47/N48/N50; N52 is recorded as observation only.


### Fixed
- N47: `tool.fs.list` was not registered at all. Added it to `default_tools()`, the `tool` plugin capability/implementation, and the `Safe` governance registration; it lists one directory level inside the project workspace with `name` / `kind` / `bytes`, caps at 200 entries, and rejects path escape. The description explicitly covers directory listing, `ls`, and “do not use tool.shell”. Tests: `tool_fs_list_returns_directory_entries`, `default_tools_advertise_fs_list_for_directory_queries`, `tool_fs_list_is_discoverable_and_lists_directory`.
- N48: empty-name tool calls are intercepted before execution and never emit `tool.call(name="")`. The first two cumulative empty calls emit `model.retry(reason=empty_tool_name)` with a correction injected as a system message; the third terminates the turn with `chat.finished(status=failed)` instead of looping to timeout. Test: `empty_tool_name_is_rejected_corrected_and_circuit_broken`; context test `model_retry_correction_enters_context_only_when_message_present`.

### Added
- `tool.fs.list` as a read-only tool, including the schema, plugin manifest capability, implementation and system-prompt guidance.
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.9.md`, `data/tool-small-rc.4.9.csv` and `data/review-and-xml-rc.4.9-targeted.csv`; the report index is now 16 reports.

### Changed
- N49: no model capability probing. Unsupported-tools errors from models such as `deepseek-r1` still pass through unchanged; the user chooses the model.
- N50: the system prompt now requires a file tool before answering about file content, existence or directory contents. Prompt-only, no hard gate.

### Documentation
- Linux suite: 223 items, 222 passed, 1 ignored (89 lib, 35 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 43 integration with 42 passed and 1 ignored).
- Added bilingual rc.4.A change notes; README, Windows guide, verification report and wire-format version now target rc.4.A.
- Windows x64 package sizes, SHA-256 and Wine smoke results are recorded in the verification report and release notes; Wine is not a Windows baseline.

## [1.2.1-rc.4.9] - 2026-11-27

### Fixed
- N43: empty judge evidence is no longer grouped with “evidence too short”. `parse_verdict` checks the empty string first and returns “invalid vote”; the engine raises only that vote's budget from two to three attempts and the retry note says it is not a failed criterion. Tests: `verdict_empty_evidence_is_invalid_vote_not_short_evidence`, `review_gate_empty_evidence_retries_and_approves`.
- N44: when the body is already generated and only the trailing pseudo-XML marker is malformed, the provider keeps the body, emits `review.warn`, and no longer sends `error` that fails the round. `done` carries the full `text` and optional `warn`; `strip_malformed_tool_markup` only cuts the tail. Tests: `malformed_xml_tail_is_stripped_after_content_is_kept`, `provider_malformed_xml_tail_keeps_answer_and_warns`.
- N45: the math/proof prompt now says: keep a sound derivation; if you choose to verify, call the tool and wait; never negate an existing derivation without a tool result. Test: `system_prompt_separates_content_output_from_file_creation`.

### Added
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.8.md` and `data/math-papers-rc.4.8-targeted.csv`; the report index is now 15 reports.

### Changed
- `review.warn` payload adds `source` / `kind` / `model` / `retry`; `parse_verdict` distinguishes “evidence 为空” from “evidence 过短”.
- N46 gets prompt pacing only; no hard length gate.

### Documentation
- Linux suite: 217 items, 216 passed, 1 ignored (87 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 41 integration with 40 passed and 1 ignored); `scripts/ci.sh` passed.
- Linux release bench: kernel 2,581,680 B; warm P50 1.383/1.366/1.384 ms; cold P50 6.497/6.355/7.418 ms; all eight boolean gates true; reliability high on all three.
- Windows x64: 10 exes, kernel 2,320,896 B, system DLLs only. Wine smoke passed `version`/`doctor`/three bench runs/serve/chat and one N42 reconnect (`run=3`); 6 of 8 Wine gates passed, with `boot_lt_100ms` and `cold_spawn_lt_250ms` red; Wine is not a Windows baseline.
- Added bilingual rc.4.9 change notes; README, Windows guide, verification report and wire-format version now target rc.4.9.

## [1.2.1-rc.4.8] - 2026-11-27

### Fixed
- N40: ML02 formula checks now accept `π²/6`, `π^2/6`, `π^{2}/6`, `pi^2/6`, `(π^2)/6`, `(π²)/6`, `\frac{\pi^2}{6}`, `\dfrac{\pi^2}{6}`, `\frac{\pi^{2}}{6}`, `\frac{1}{6}\pi^2`, `\zeta(2)` and `ζ(2)`; ML10 also accepts `\frac{\pi}{16}` and `\dfrac{\pi}{16}`. Regression test: `math_paper_formula_variants_and_steps_are_scored`. This is still regex coverage, not numeric equivalence.
- N41: ML10 is split into four one-point checks: substitution method, substitution expansion, reduction/double angle, and the `π/16` result. Both trig-substitution and Beta routes can earn their steps.
- N42: stale turns no longer leak into a new client. `Session.run_id` gives each `chat.send` a generation; `run_turn` exits silently when superseded; `cancel_connection` invalidates the old run and marks the session `Cancelled`; `session.create` cleans an old holder; the `chat` CLI only accepts `chat.finished` with its own `run`. Reproduced 1/5 on rc.4.7, 5/5 clean on rc.4.8. Test: `killed_client_does_not_leak_or_block_next_run`.

### Added
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.7.md` and `data/math-papers-rc.4.7.csv` (28 per-question scores); the report index is now 14 reports.

### Changed
- `chat.send` result adds `run`; `chat.finished.payload` adds `run`. Both are additive; old clients can ignore them, but clients that do not filter by run can still see stale events.
- `session.create` now cancels an old same-session holder owned by another connection before taking over.

### Documentation
- Linux suite: 211 items, 210 passed, 1 ignored (83 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 38 integration).
- Linux release bench: kernel 2,581,016 B; warm P50 1.408/1.356/1.338 ms; cold P50 5.786/5.432/5.320 ms; all eight boolean gates true; reliability high on all three.
- Windows x64: 10 exes, kernel 2,320,896 B, system DLLs only. Wine smoke passes `version`/`doctor`/bench/serve/chat and one N42 reconnect; Wine is not a Windows baseline.
- Added bilingual rc.4.8 change notes; README, Windows guide, verification report and wire-format version now target rc.4.8.

## [1.2.1-rc.4.7] - 2026-11-26

### Fixed
- N36: judge evidence now uses a Chinese/English-aware floor: at least 6 CJK characters, 3 English words, or 10 ASCII alphanumeric characters. The 9-character `三条要点已写入文件` quote is accepted; placeholders and prompt echoes are still rejected. Tests: `verdict_accepts_short_chinese_evidence`, `verdict_accepts_three_word_english_evidence`.
- N37: a `permission_denied` `tool.result` carries a `hint` telling the model not to retry the same tool and to finish in prose; the system prompt repeats that rule and requires full math/proof derivations.
- N38: the system prompt requires math/proof answers to cover givens, each transformation and the conclusion; title-only or final-answer-only stops are explicitly discouraged. This is prompt mitigation, not an automatic continuation gate.
- N39: documented formula-spelling sensitivity in the math-paper scoring rules; ML02 accepts `π^2/6`, `pi^2/6` and `\frac{\pi^2}{6}`.

### Added
- Public exam-papers library adds `math-small` (8 questions / 25 points) and `math-large` (20 / 56), now 7 papers / 90 questions / 252 points.
- `docs/model-test-reports/reports/Windows真机复测报告-v1.2.1-rc.4.6.md` and `data/math-papers-rc.4.6.csv`; the report index is now 13 reports.

### Changed
- `tool.result` for denied tools adds `hint`; `review.verdict` fields are unchanged.
- English and Chinese change notes for rc.4.7; README status and Windows guide now target rc.4.7.

### Documentation
- Linux suite: 208 items, 207 passed, 1 ignored (83 lib, 34 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 36 integration).
- N37 still requires `tool.shell` to be allowed when a math run should use sympy; N38 and N36 still need a Windows real-model retest.

## [1.2.1-rc.4.6] - 2026-11-26

### Fixed
- N32: judge output no longer dies on Windows path backslashes. `src/review.rs` parses standard JSON first, then repairs only invalid escapes / raw control characters inside strings; `json_slice` accepts objects and arrays. Evidence paths sent to the judge use `/`, and the judge prompt requires `/` and `\\`. Tests: `verdict_repairs_windows_backslash_escapes`, `rubric_repairs_windows_backslash_escapes`, `json_slice_accepts_top_level_array`.
- N33: `Config.max_output` (default 2048, range 128–8192) replaces the two hard-coded 512 `ModelProfile` caps; `run_model` and review calls pass it to the provider; Ollama gets `options.num_predict`, OpenAI-compatible gets `max_tokens`. `ModelMessage` exposes `truncated`, and a review role ending with `finish=length` fails and retries. Tests: `truncated_review_output_is_an_error`, provider request assertions.
- N34: `bench --json` `gates` now contains only boolean verdicts; `diagnostics` holds platform, raw readings, status, thresholds and reliability; `advisory_gates` holds advisory items. CI rejects non-boolean `gates`. Consumers must read `write_gate_status` / `write_gate_raw` from `diagnostics`.
- N35: `env_fingerprint` adds `cpu_load_pct` from Linux `loadavg_1m/cpu_count` or Windows `GetSystemTimes`; `merge_reliability` takes the worse of memory and CPU (≥70 medium, ≥85 low). `reliability_basis` reports both dimensions. Tests: `reliability_uses_worse_of_memory_and_cpu`, `env_fingerprint_reports_cpu_and_memory_basis`.

### Changed
- Extracted `src/review.rs` (924 lines) from `src/bin/plugin.rs`; `plugin.rs` drops from 3,028 to 2,219 lines. `parse_rubric_with_input` keeps one early `file_task` branch and removes the unreachable duplicate.
- Rebuilt the Chinese/English Rust UI generation chain from the rc.3.6 166/72 baseline; `tui_en.rs` and `kernel_en.rs` are regenerated, have no Chinese residue, and regeneration is deterministic.
- `gen-en-ui.py` generates Rust UI only. `web/app.en.js` + `web/index.en.html` are an independent bundle checked by `scripts/check-en-web.py`; the English attachment send path and `file.attach` 60 s timeout are restored.
- `scripts/ci.sh` now checks generated-source consistency, Web bundle structure and boolean-only `gates`.

### Documentation
- Added the code-accumulation audit (Chinese and English) and the rc.4.6 change notes.
- Archived `Windows真机复测报告-v1.2.1-rc.4.5.md`; the report index now has 12 reports.
- Linux suite: 206 items, 205 passed, 1 ignored. Release bench three runs: kernel 2,578,496 B; warm P50 1.276/1.275/1.285 ms; cold P50 4.469/5.033/5.272 ms; all boolean gates true, `write_gate_status:"pass"`, `write_gate_raw:true`, `reliability_basis:"mem=17%,cpu=68%"`.

## [1.2.1-rc.4.5] - 2026-11-26

### Fixed
- N29: explicit write-file tasks no longer require guide hard criteria. `parse_rubric_with_input` keeps judge-only items and strips `must_include` / `min_points` / `pattern` and related deterministic keys when `file_task` is true, so `must_include:["-"]` no longer trips the two-character term rule. `review_prepare` skips the zero-hard-criteria retry for file tasks. Tests: `review_rubric_file_task_bypasses_symbol_term_limit`; the write-task integration fixture now reproduces the N29 bad-symbol rubric and still requires `approved` with judge `votes>0`.
- N30: on Windows, a write P95 of 10–20 ms is `advisory` instead of a red gate; above 20 ms still fails. `bench --json` gains `write_gate_status` and `write_gate_raw`, and the platform write key uses the effective result. Linux keeps the 100 µs limit. Test: `write_gate_marks_windows_edge_jitter_as_advisory`; CI validates both new fields.
- N31: the large-1 L17 list scorer now recognises `**1.**` bold numbering in addition to `1.`, `-` and `*`. This is a test-scoring change, not a product change.

### Documentation
- Archived `Windows真机复测报告-v1.2.1-rc.4.4.md` and updated both report indexes to 11 reports.
- Added `docs/model-test-reports/exam-papers/` with five papers (62 questions / 171 points), a corrected index and no local runner or historical results.
- Linux suite: 201 tests, 200 passed, 1 ignored. Release bench three runs: kernel 2,568,840 B; warm P50 1.182/1.194/1.176 ms; cold P50 3.413/3.239/3.160 ms; all required gates true, `write_gate_status:"pass"`, `write_gate_raw:true`.

## [1.2.1-rc.4.4] - 2026-11-26

### Fixed
- N23: `Server::stop` now retries the wake connection for a 3 s budget at 20 ms intervals, and bench warm/RPC joins poll `is_finished` with a 5 s deadline instead of joining forever. `scripts/ci.sh` wraps `bench --json` in `timeout 90` and validates the seven release gates.
- N24: explicit write-file tasks route all guide criteria to the judge, strip deterministic keys, and carry `tool.fs.write` success plus file content as evidence. A successful write followed by malformed XML/empty output falls back to a deterministic written-path answer instead of `failed`. Tests: `review_rubric_moves_file_task_terms_to_judge`, `review_rubric_keeps_hard_items_for_code_tasks`, `write_fallback_names_the_file_without_claiming_missing_content`; integration requires judge `votes>0`.
- N25: XML function open tags missing `>` are cut at the newline or parameter marker, and parameter open tags tolerate the same omission. Test: `malformed_xml_function_open_without_gt_is_recovered`.
- N26: comparison answers must cover each requested axis across mechanism/connection, reliability/consistency, performance/overhead and scenarios, one line per dimension. Test: updated `system_prompt_distinguishes_brevity_from_coverage`.
- N27: `BenchTempDir` removes bench temp dirs on Drop; startup clears `fa-bench-*` older than 24 hours without touching fresh directories.
- TUI: `draw` now takes `&mut App` and clamps `chat_scroll` to `max_scroll`, so overscrolling at the top no longer delays the next Down. Test: `chat_scroll_is_clamped_after_overscrolling_at_top` in both TUIs.

### Documentation
- N28 (Q7 bold headings not recognized by the list scorer) is recorded as a test-side limitation, not a product change.
- Windows x64 cross-compiles ten exes with system-DLL-only imports; Wine 6.0.3 passed `version` and three `bench --json` runs with a temporary `bcryptprimitives` stub, while cold-spawn/RSS are not a Windows baseline.
- Linux suite: 198 tests, 197 passed, 1 ignored. Release bench three runs: kernel 2,568,520 B; warm P50 1.221/1.198/1.174 ms; cold P50 3.567/3.060/3.099 ms; all gates true.

## [1.2.1-rc.4.3] - 2026-11-25

### Fixed
- N19: `serve` used the retrying `ipc::connect` to detect an existing kernel, so a clean install root waited the full 3-second pipe-retry deadline before starting and appeared as a fixed ~3.18 s cold spawn. Added one-shot `ipc::try_connect`; `serve`, `wait_ready`, the smoke probe and `Server::stop` use it, while normal clients keep the bounded retry. Test: `try_connect_does_not_enter_the_retry_deadline`.
- N20: the system prompt now distinguishes content answers from file creation. Code, text, plans and translations go in the response by default; file tools run only when the user explicitly asks to save, write or create a file. Test: `system_prompt_separates_content_output_from_file_creation`.
- N21: list/comparison answers must map their first-level items to the requested axes; when the user gives no axes, cover mechanism, reliability, performance/overhead and scenarios instead of repeating one dimension with synonyms. Test: `system_prompt_distinguishes_brevity_from_coverage`.
- N22: explicit write-file tasks now give review-gate the successful `tool.fs.write` path and content as labelled evidence, so the judge checks the file instead of demanding a verbatim final answer. The prompt also stops repeated post-write reads. Tests: `review_file_evidence_is_only_for_explicit_write_tasks`, `review_answer_includes_written_file_content_before_final_answer`, `review_gate_validates_written_file_content_instead_of_answer_wording`.

### Added
- `docs/model-test-reports/`: nine curated Windows real-machine reports with reusable local-model data, plus CSVs for the rc.4.1 four-task comparison, the rc.4.2 seven-question exam and the rc.2 → rc.4 review-gate milestones.

## [1.2.1-rc.4.2] - 2026-11-25

### Fixed
- N15: the context parser recovers Qwen/Ollama XML-style function/parameter tool calls (both `=` and `name="..."` forms, values until the parameter close tag, missing function close tolerated), and the Ollama provider salvages a parsed call from the accumulated stream instead of terminating the turn on the XML error. Tests: `xml_function_parameter_fallback`, `malformed_xml_function_without_close_is_recovered`.
- N16: Windows `ipc::connect` retries `ERROR_FILE_NOT_FOUND(2)` and `ERROR_PIPE_NOT_CONNECTED(233)` as well as `ERROR_PIPE_BUSY` within its 3-second deadline; `bench` creates the `rpc` directory explicitly and retries `Client::connect` for up to 10 seconds after `wait_ready`. Linux behavior is unchanged.
- N17: `bench --json` no longer puts `boot_gate_trusted` in `gates`; it moves to `advisory_gates` with `boot_gate_status` and `reliability`, so a low-reliability host is not counted as a failed release gate. `metrics` keeps the field for diagnostics; human output prints the advisory line separately.
- N18: the system prompt keeps default brevity but requires full coverage when the user asks to list, compare, enumerate, or explain all points. Test: `system_prompt_distinguishes_brevity_from_coverage`.

## [1.2.1-rc.4.1] - 2026-11-25

### Fixed
- N10: path/file `must_include` values use a 64-character limit (`PATH_MUST_INCLUDE_MAX_CHARS`) while ordinary terms keep 12; `workspace/notes.txt` is accepted, an overlong path is rejected with a `pattern/regex` suggestion.
- N11: plain-text `tool_call <name> <json>` output is recovered by the context parser; `tool_fs_read`/`tool_fs_write`/`tool_fs_list`/`tool_shell` aliases normalize to standard names, and review feedback carries a tool-format guard.
- N12: search/news/fetch results are also written to `data/web-artifacts/<session>/` as `audit_artifact`; workspace `artifact` remains.
- N13: an accepted rubric is written to `data/review-artifacts/<session>/<ms>-rubric-final.json` with the normalized `match`/`min_matches`; `review.guide` gains `final_artifact`.

### Changed
- Documentation records N14: multi-task long flows need a ≥7B exec model and repeated sampling; 4B results are observational, not a regression gate.

## [1.2.1-rc.4] - 2026-11-25

### Fixed
- N5: `must_include` now supports `match: "any" | "all" | "min"` plus `min_matches`. A multi-term item defaults to `min` with `ceil(n/2)` required matches instead of requiring every literal; protocol constraints can opt into `all`, and `any` covers one-of lists. Hardcheck reports `{hits}/{total}` and no longer fails a semantically correct paraphrase just because all terms are not present.
- N6: subjective criteria (`准确/准确无误/完整/正确/恰当/专业/规范/流畅/自然`, plus the existing readability words) may not use `must_not_include`; a banned word that already appears in the user input also rejects the guide. This prevents “术语准确” from banning `软件/硬件/计算机` and failing every correct answer. N4's fixture-item drop remains covered by the rc.3.5 raw regression test.
- N7: bench uses a unique temporary directory per run (`fa-bench-<pid>-<random>`), so a recycled Windows PID or stale directory cannot produce `os error 2`; I/O failures carry the operation and path, and `bench --json` returns `{"ok":false,"code":"artifact_missing"|"bench_failed","error":...}`.
- N8: identical tool calls in one model reply are de-duplicated before execution; every `tool.call` event carries `attempt` and `call_index`, so a retry-chain replay is distinguishable instead of silently executing twice.
- N9: when `metrics.env.reliability` is not `high`, the boot gate is marked `boot_gate_status:"advisory"` with `boot_gate_raw` preserved; `gates.boot_lt_*` is no longer a red failure caused only by host memory pressure. `reliability` is copied into gates and metrics.

### Added
- Web search/news/fetch results are persisted as pretty JSON under `workspace/<project>/.featheagent/search/<timestamp>-<tool>.json`; the tool result gains `artifact` and `artifact_kind`, and a write failure is reported as `persist_error` without failing the search.
- WebUI file attachment: a `+` button opens the native file picker, uploads bytes over HTTP RPC (`file.attach`, base64, 8 MiB file limit / 12 MiB request limit), and shows removable chips with the kernel-returned path. TUI supports `@<path>` and `@"path with spaces"`; it checks `is_file` before calling `file.prepare`.
- Kernel `file.attach` / `file.prepare`: rechecks existence, copies files outside the install root to `workspace/default/uploads/`, and returns the model-facing path; browser uploads always land in the default workspace. Tests: upload to default workspace, outside-path copy/inside-path passthrough, attachment parser (plain/quoted/email), base64 round-trip, search artifact JSON.

### Changed
- `GUIDE_SYSTEM` explains `match`/`min_matches` and forbids subjective `must_not_include`.
- `bench` JSON adds `boot_gate_raw`, `boot_gate_trusted`, `boot_gate_status`, `reliability`.

## [1.2.1-rc.3.6] - 2026-11-25

### Fixed
- N1: `must_include` is term-only. `GUIDE_SYSTEM` allows proper nouns, terms, file names, commands or fixed forms of 2–12 characters and rejects conceptual descriptions, sentences and connection words (`和/与/及/或/是/的/了`). `MUST_INCLUDE_MAX_CHARS` is 12; `must_not_include` keeps a separate 20-character limit. `review.hardcheck` splits the phrase into terms at whitespace, `、`, `，`, `,`, `；`, `;` and `/`, and requires every term; the reported `管理计算机硬件和资源` is rejected at guide time, while `管理计算机硬件 资源` can match a paraphrase.
- N2: `util::percentile` sorts its own samples. Bench computes `boot_p50`/`boot_p90` once, reuses both, and exposes `metrics.boot_percentiles_consistent` and `gates.metrics_consistent`; P50 ≤ P90 is now structural.
- N3: `run_turn` retries empty responses twice (temperatures 0.70/0.75) and malformed Ollama tool calls twice with a JSON-format correction, each emitting `model.retry` (`reason:"empty"` / `"tool_format"`). A plugin crash still restarts once; `failed` is emitted only after the budget.
- N4: a rubric item whose `must_not_include` contains `REVIEW-FINAL`, `REVIEW-START`, `<...>`, `__FILL`, `{{` or `}}` is dropped as one item with `review.warn`.

### Added
- English editions of all five top-level binaries: `featheragent-en`, `featheragent-tui-en`, `featheragent-webui-en`, `feather-plugin-en`, `feather-storage-en`. The `-en` suffix selects English assets in the WebUI; kernel/TUI use separate English source targets; plugin/storage are protocol-only aliases.
- Windows zip contains ten exes (five Chinese + five `-en`); Linux core contains eight binaries (four Chinese + four `-en`); the WebUI package contains both language editions.
- Tests: `percentile_works_on_unsorted_samples_and_p50_le_p90`, `tool_format_error_detector_covers_ollama_and_json_errors`, `review_rubric_rejects_conceptual_must_include_with_connective`, `review_rubric_rejects_one_char_must_include`, `review_hardcheck_matches_include_terms_across_wording`, `review_rubric_drops_fixture_must_not_include_item`, `english_suffix_selects_english_assets`.

### Changed
- Linux automation: **162 test executions, 161 passed, 1 ignored**; the English worker/WebUI alias targets repeat 26 plugin and 4 WebUI cases. `fmt` and `clippy -D warnings` pass.
- Bench: warm P50 1.142/1.167/1.163 ms, P90 1.761/1.190/1.170 ms; cold 3.722/2.324/2.262 ms; all gates true.
- No wire message, contract, provider, storage, tool or plugin setting changed. `bench` fields are additive.

## [1.2.1-rc.3.5] - 2026-11-25

### Fixed
- M1: the guide no longer turns placeholder examples into criteria. `GUIDE_SYSTEM` uses `__FILL_*__` tokens, forbids discussing placeholders/templates inside a criterion, and `review.parse_rubric` drops self-referential placeholder items while keeping real ones. The a2 rubric now keeps `c1`/`c3`, drops `c2`, emits `review.warn`, and no longer degrades the round.
- M1: `must_include` accepts a string array (`["SYN","ACK"]`) and hardcheck requires every phrase instead of treating the item as description-only.
- M3: subjective description items (concise, clear, well-formatted, …) are marked `advisory` and excluded from both hardcheck and judge, with a `review.warn` note. The kernel also rejects a rubric that has no executable criterion at all after retries, instead of accepting it because it is non-empty.
- M4: the S3 t6 prompt now explicitly requires one `tool.fs.read` call and forbids answering from guesswork.

### Added
- `review.parse_rubric` returns `advisory` ids; `review.warn` reports dropped placeholder items and subjective downgrades.
- Tests: placeholder-meta stripping, subjective advisory marking, array `must_include`, plus integration `review_gate_drops_placeholder_meta_item_and_approves` and `review_gate_subjective_criterion_is_advisory`.

### Changed
- `GUIDE_SYSTEM` rules 8/9: examples only show field names, and subjective criteria are disallowed in favour of countable checks.
- No wire message, contract, provider, storage, tool or plugin setting changed.

## [1.2.1-rc.3.4] - 2026-11-25

### Fixed
- L1: the guide no longer copies the JSON schema. Every example value in `GUIDE_SYSTEM` is now an angle-bracket placeholder (`<...>`), the mock-only `REVIEW-FINAL` is gone, and `review.parse_rubric` rejects placeholder text in `criterion` / `check` / `must_include` / `must_not_include`. A `must_include` of `REVIEW-FINAL` / `REVIEW-START` is rejected when it does not appear in the user input. The check is limited to those mock markers so domain terms such as `HTTP` or `JSON` are not rejected.
- L2: a missing `must_include` evidence line no longer echoes the literal phrase. It says the answer does not cover the requirement in the named criterion, so the exec model has no label to paste at the end of the answer.
- The rubric parser now receives the user input, which is needed to tell fixture tokens from real tasks.

### Added
- Review artifacts: every guide and judge model call is written to `<data>/review-artifacts/<session>/` before parsing. Guide files are `<unix-ms>-guide-a<attempt>.json`; judge files are `<unix-ms>-judge-v<vote>-a<attempt>.json`, and each keeps the raw output plus parse error.
- `review.guide` carries `artifact`; `review.verdict` carries `attempts`, `votes`, and `artifacts`. Artifact writing is best-effort and never degrades the gate.
- Tests: `review_rubric_rejects_schema_placeholders`, `review_hardcheck_does_not_leak_must_include_literal`, and end-to-end artifact assertions in `review_gate_three_roles_retry_and_approve`.

### Changed
- Rubric validation is stricter: a guide that copies schema text is rejected and retried instead of producing an impossible criterion.
- No plugin setting changed; `plugins/review-gate/plugin.json` still declares 14 fields, and artifacts are always recorded.

## [1.2.1-rc.3.3] - 2026-11-25

### Fixed
- K1: criteria are routed before the judge. `must_include` / `must_not_include` / `min_points` / `pattern` / `regex` are settled by `review.hardcheck`; only description items go to `review.judge`, so a passing negative criterion no longer needs “answer text” that cannot exist.
- K2: an incomplete judge verdict is reinjected with the full item-id list and retried inside the same vote; one omitted item no longer degrades the whole round.
- K3: `bench --json` adds `boot_ms_p90` and `boot_sample_count`; the gate still uses the median, but the tail is visible.
- K4: `metrics.env` reports `mem_load_pct` on Linux too, plus `reliability` and a `note` when memory load is ≥85%; gates stay green, the reading is annotated.

### Added
- `review` criterion `regex` with `min_matches` (1–50, 200-character pattern limit), validated during guide.
- `hardcheck.pattern_engine` (`glob` default / `regex`), `criteria_routing` (`auto` default / `hardcheck_only` / `judge_only`).
- Serial `judge.votes` (1 or 3), `majority` aggregation, `early_stop_on_agreement`; temperatures base / +0.05 / +0.10 capped at 0.2; peak model concurrency remains 1.

### Changed
- `plugins/review-gate/plugin.json` declares 14 settings fields (was 9); TUI and WebUI render them generically.
- `review.warn` text for `min_points` now says the item is accepted as a soft criterion, and `hardcheck_only` warns how many description items were not evaluated.

## [1.2.1-rc.3.2] - 2026-11-24

### Fixed
- J1: `min_points` no longer kills a round by itself. `count_points` now also recognises Chinese semicolon-separated clauses, bold sub-headings and blank-line paragraphs (taking the maximum, capped at 12); a shortfall is returned as a soft item, the engine emits `review.warn` and passes a machine-count note to the judge, which decides from the answer itself.
- J2: review feedback no longer uses bare `c1:` prefixes that the exec model copied into its answer. Items are labelled `〔1〕`/`〔2〕` and the prompt explicitly forbids writing those numbers or `c1/c2`-style ids into the answer.
- `featheragent-tui version` / `featheragent-webui version` now print `FeatherAgent TUI` / `FeatherAgent WebUI` (binary names unchanged).

### Added
- Bench environment fingerprint in `bench --json` under `metrics.env`: capture time, CPU count, load average, total/available memory and uptime where the platform exposes them, plus one human-readable line. Gates are unchanged.

## [1.2.1-rc.3.1] - 2026-11-24

### Fixed
- Review-gate on a real 7B guide: the guide prompt now ships a literal JSON schema and few-shot; `review.guide` accepts `feedback` and `review_prepare` reinjects the previous `review.parse_rubric` error instead of resending the same prompt (3 attempts).
- `review.parse_rubric` accepts 1–5 items, keeps description-only items as `judge_only`, and only requires one hard criterion across the rubric; an always-soft rubric ends in judge-only evaluation with `review.warn` instead of `degraded`.
- `tools/s3_batch.py` t6 now allows exactly one tool call and forbids `tool.shell` / `tool.ping`.

### Added
- `EventKind::ReviewWarn` (`review.warn`, code 29) for rubric quality warnings and rejected attempts.
- `SettingField.options_source` / `allow_custom`; `plugins/review-gate/plugin.json` declares model fields as `models`, so TUI and WebUI show a real dropdown fed by `provider.models` (manual entry still allowed).
- `tool.confirm_request` carries `arguments` and a human-readable `preview`; TUI gets a permission popup and WebUI shows the command in its modal.

### Changed
- TUI plugin page: Enter on any value field saves the form (enable row toggles then saves).
- User-visible product name is **FeatherAgent** (binaries, subcommands, package names and paths unchanged).

## [1.2.1-rc.3] - 2026-11-24

### Added

- `manifest.settings` plugin contract: `root`, `title`, `description`, and `fields[]` limited to `bool|int|number|string|enum` with `default`, range, options, and optional absolute `path`.
- `plugin.settings` RPC returning the declared schema plus current values and defaults; undeclared plugins return a business error.
- `Config.plugin_settings` namespace for plugins that declare no `root`.

### Changed

- Plugin settings are no longer hard-coded into the general settings page: TUI and WebUI render every plugin's declared form generically, so adding a plugin needs no front-end change.
- The registry persists each plugin's settings schema and backfills entries registered before this release.
- `config.set` validates declared paths (type, range, enum) and creates missing parents on first write; undeclared `plugin_settings.<name>` keys are rejected.
- Plugin sidebars and detail headers show the plugin name, with category as secondary text.

### Fixed

- H1: rubrics are now 2–5 phrase-only items (`must_include` ≤20 characters, no sentence-like phrases) with at least one `must_include` and at least one non-substring criterion (`must_not_include`, `min_points`, `pattern`); the hardcheck covers all four kinds before the judge runs.
- H2: judge evidence and the verdict summary must be a verbatim contiguous ≥10-character window of the answer; prompt echoes and placeholders are rejected.
- H3: unknown tool names return `未知工具 … 可用工具：…` as a normal tool error instead of a forwarded RPC failure.
- H4: S3 t5 requires calling `tool.fs.read` and t6 requires exactly one call, making the S3 rate reproducible.

## [1.2.1-rc.2.1] - 2026-11-24

### Fixed

- R-01: native Ollama model discovery now probes `/api/tags` instead of `/models`; TUI and WebUI model lists work again for `provider-ollama`.
- R-02: TUI `/settings` now edits and saves all review-gate fields (enabled, rounds, guide/exec/judge model and temperature), validates temperature ranges, and scrolls the 19-field form.
- R-03: review rubrics require a literal `must_include`; the kernel hard-checks it before the judge, and revision feedback now carries `criterion` and `check`.
- R-04: judge evidence shorter than 10 characters is rejected and the judge is retried once; guide rubrics are retried once; empty review responses retry once.
- R-05: `chat.finished.status` is now `ok`, `unapproved`, or `degraded` according to the review result; `review.status` and normalized verdict `items` are exposed.

### Changed

- TUI and WebUI review hints recommend a ≥7B guide/judge model because 4B models may not produce a compliant literal rubric.

## [1.2.1-rc.2] - 2026-11-24

### Fixed

- P0: an empty provider API key inserted a blank line before `Content-Length`, terminating HTTP headers early. Ollama and OpenAI-compatible requests went out with no visible body (`400 missing request body`). Headers are now appended line by line; body and `Content-Length` are always present.
- P1: review-gate guide/exec/judge temperature ranges are enforced regardless of `enabled`, and invalid values are rejected before `config.json` is written.
- P2: `serve` prints the effective model/provider/base URL and their source; a CLI/config conflict emits an explicit warning.
- Embedding requests now carry the active model instead of the provider default.

### Added

- Regression tests for empty-key request bodies (`/api/chat` and `/api/embed`), raw header/body layout, and review-gate range rejection.

## [1.2.1-rc.1] - 2026-11-24

### Added

- English is now the primary documentation language. Chinese editions use the `.zh-CN.md` suffix; root and core documents have both editions.
- TUI and WebUI are **Chinese-only**. The `--lang` switch and the English UI asset set were removed in a follow-up; the kernel stays language-neutral.
- WebUI package documentation includes both the English test guide and the Chinese edition.
- The Windows executable icon and the WebUI favicon now use the transparent-background feather icon. `logo-tile.png` remains the opaque tile for Apple touch icons.
- `review-gate` loop plugin: guide → exec → judge, structured rubric/verdict, evidence-required approval, 1–5 revision rounds, review events, and WebUI settings.
- Local provider plugins: `provider-llamacpp`, `provider-ninfer`, `provider-lmstudio`, `provider-vllm`, and generic `provider-openai`, all OpenAI-compatible.
- Optional Bearer API key for all providers, including Ollama native and OpenAI-compatible paths; TUI and WebUI fields store it locally.

### Fixed

- R1 startup gate: warm boot now uses one install root with one discarded warm-up and five samples; cold spawn is measured separately with its own gate. This removes the Windows plugin-registration/AV spikes from the 100 ms warm line.

### Changed

- `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, architecture, verification report, Wire Format, Windows test guide, and v1.2.0-rc.1 change note are English by default.
- Historical Windows retest notes remain Chinese-only and are renamed with `.zh-CN.md`.
- Bench schema now exposes `boot_mode`, `boot_samples_ms`, `boot_warmup_discarded_ms`, `cold_spawn_mode`, `cold_spawn_ms_p50`, and platform-specific cold gates. `spawn_to_socket_ms_min` remains as a compatibility alias.

## [1.2.0-rc.1] - 2026-11-23

### Added

- MIT `LICENSE`, plus `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and this CHANGELOG.
- Local CI `scripts/ci.sh`: Linux fmt/clippy/test/release build; `--with-windows` adds Windows x64 cross-compilation and checks `.rsrc` and MinGW runtime DLLs.
- `.github/CODEOWNERS` and a Pull Request template.
- `scripts/version-check.sh`: validates Cargo, lock file, five plugin manifests, and the WebUI version placeholder.
- `scripts/build-linux.sh`: Linux version gate + `--locked` build entry point.
- `docs/v1.2.0-rc.1-Changes.md`; README adds a platform support matrix and a tested/untested table.

### Fixed

- `web.search` / `web.news` `count` accepts numeric strings (`"5"`) and normalizes them to integers before kernel forwarding; the schema remains integer.
- TUI plugin-page title is no longer hard-coded to `v1.1.8`; it uses `CARGO_PKG_VERSION`.
- WebUI header version is injected as `{{VERSION}}` at startup instead of being hard-coded.
- Local-search User-Agent version uses `CARGO_PKG_VERSION`.
- `featheragent --version` no longer starts the kernel by mistake; TUI/WebUI gain `--version` / `--help`.
- Fixed 16 clippy findings (type aliases, range loops, `&Path`, `checked_div`, sorting, and more), bringing `cargo clippy -D warnings` to zero.
- Integration-test version assertions use the current package version, avoiding false failures at release time.

### Changed

- Windows PE resources gain `FileVersion` / `ProductVersion` / MIT copyright; CompanyName becomes `FeatherAgent contributors`.
- Linux and Windows packages both include `LICENSE`; Windows also includes SECURITY/CONTRIBUTING/CODE_OF_CONDUCT/CHANGELOG.
- `Cargo.toml` gains `license = "MIT"`, `repository`, `readme`, `authors`, and `rust-version = "1.80"`.

### Security

- Scanned all commit history and the working tree: no `sk-*`, `ghp_*`, AKIA, private keys, `.env`, or large-binary leaks; only `target/`, `dist/`, and `__pycache__/` are ignored.

### Verification

- Linux: **86/86** automation tests pass (57 lib + 2 plugin + 2 kernel + 3 TUI + 3 WebUI + 2 golden + 17 integration); one network-dependent case passes separately.
- `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` pass.
- Windows x64 cross-compiles five exes; hashes are in the release assets and manifest.

## [1.1.9] - 2026-11-23

### Fixed

- Project workspace path double nesting: `tool_base()` strips only one current-project prefix.
- `/stop` reported `failed` after an early stop: cancellation emits an empty `finish=interrupted` message and maps state to `stopped/cancelled`.
- WebSocket page stuck at `running` after 15 seconds idle: the event thread continues forwarding after timeouts and exits only when the connection closes.
- `tools/s3_batch.py` adapted to project-level workspaces, unique sessions, and disk-write assertions.

### Added

- TUI/WebUI assistant Markdown rendering (headings, lists, quotes, code blocks, inline styles, links).
- WebUI/Windows feather icons (favicon, logo, resources in all five exes).
- Keyless local web search (Bing/DuckDuckGo/Wikipedia/HN/GitHub plus news/fetch/suggest/status), `search_provider=local` by default.
