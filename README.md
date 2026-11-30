# FeatherAgent

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-orange.svg)](https://www.rust-lang.org/)

A context engine for **1B–14B local models**, plus a **tiny, zero-runtime-dependency** portable agent kernel.

> **Built primarily by an AI agent.** The code, tests, documentation and release flow are mainly produced and maintained by an autonomous agent; human involvement focuses on direction, acceptance and real-hardware verification.

**Why it exists:** to take the repetitive, mechanical parts of an agent's work off the orchestrator's hands. The orchestrator keeps the steps that need judgment and hands the high-volume, low-risk chores to a 1B–14B model on the same machine — no cloud round trip, no per-token bill, no context the frontier model has to carry.

> English is the primary documentation language. Chinese editions use the `.zh-CN.md` suffix, e.g. [README.zh-CN.md](README.zh-CN.md).

## Why FeatherAgent

1. **Context engineering for small models** — four-layer compression, budget accounting, tolerant parsing, KV-cache-friendly prefixes.
2. **A very small kernel** — one Rust binary; target **≤ 8 MB**, idle RSS **≤ 15 MB**, warm start **< 20 ms**.
3. **Portability** — no Node, Python, or JVM runtime. Install root, data directory, and workspace can live in separate locations.

"Everything is a plugin" is the implementation strategy, not a headline feature.

## Architecture

Three processes, two contracts, one kernel:

```text
Frontend layer (TUI in core package / standalone WebUI / third-party clients)
   │  ① Frontend Contract (IDL v1, UDS / named pipe; WebSocket bridge lives in WebUI package)
Kernel (one Rust binary ≤ 8 MB): orchestration · append-only log · plugin runtime · governance · contract
   │  ② Plugin Contract (IDL v1, stdio JSON-RPC / MCP-compatible)
Plugin process layer: context-engine · storage/index · provider-* · tool-* · bridge-*
   │
Local inference runtime (external): Ollama / llama.cpp / NInfer / LM Studio / vLLM / OpenAI-compatible servers
```

Four kernel invariants: the kernel does not understand agents · every capability is a plugin · everything is traceable (append-only event stream) · **the kernel owns no business storage**.

## Key decisions (v1.1)

| Area | Decision |
|---|---|
| Kernel language | **Rust** (flipped from Go in v1.0; Go remains a fallback option, plugins and frontends are unchanged) |
| Event log | **Custom append-only format** (segments + CRC32C + `seq` ordering, wall clock `CLOCK_REALTIME`), no SQLite |
| Index / vectors | Moved into a **separate storage plugin process** (SQLite + FTS5 by default; redb / tantivy / external service optional) |
| Plugin sandbox | Out-of-process RPC (real security boundary) + **WASM (wasmi)**; goja / JS plugins removed |
| Frontends | TUI (core package) + **WebUI** (separately distributed: web assets + `featheragent-webui` bridge + Chromium `--app` host). A native GUI is a future plugin |
| Distribution | Three artifacts: `featheragent-core` / `featheragent-webui` / `featheragent-plugins` |
| Roadmap | **Phases + gates**, no dates: Phase 0 three spikes → 1 kernel → 2 context engine → 3 storage and security → 4 WebUI → 5 distribution → 6 native GUI plugin |

## Size model (three separate metrics)

| Metric | Target | Nature |
|---|---|---|
| Out-of-box gate | soft ≤ 100 MiB / hard ≤ 1 GiB | hard assertion in CI |
| Steady-state usage | 1–2.5 GiB | monitored metric |
| User quota | 4 GiB default | visible in UI + one-click cleanup |

## Non-goals

No built-in inference engine, no model weights, no cloud account, no telemetry, no mobile client.

## Platform support matrix

> This is the **current verification state**, not a promise about future platforms. Untested platforms are not part of the release gate.

| Platform | Arch | Build path | Release form | Current state |
|---|---|---|---|---|
| Linux x64 | x86_64 | native `cargo` / `scripts/build-linux.sh` | three tar.gz artifacts | **tested** (automation, TUI PTY, WebUI, mock/Ollama integration) |
| Windows x64 | x86_64 | mingw-w64 cross-compile / `scripts/build-windows.sh` | one zip with ten exes (Chinese + English `-en`) | **tested** (v1.1.9 real hardware; rc.4.2–rc.4.11 retested; the 1.2.1-IV official line ships the rc.4.11-tested code) |
| Linux arm64 | aarch64 | no build script | none | not supported, untested |
| Windows arm64 | aarch64 | no build script | none | not supported, untested |
| Windows x86 | i686 | no build script | none | not supported, untested |
| macOS x64 / arm64 | x86_64 / aarch64 | no build script | none | not supported, untested |

## Tested / not tested

| Capability | Linux x64 | Windows x64 | Evidence / notes |
|---|---|---|---|
| Kernel startup, event log, plugin RPC | ✅ automation | ✅ v1.1.9 real hardware | Linux `cargo test`; Windows serve/chat |
| Benchmark gates (8 booleans) | ✅ 8/8 (rc.4.11) | ✅ 8/8 (rc.4.B real hardware; N53 reported advisory on a low-reliability host) | warm/cold split; Windows status labels remain advisory under medium/low reliability. The rc.4.11 Wine smoke was 6/8 (boot/cold red), not a Windows baseline |
| `review-gate` loop plugin | ✅ integration test | ✅ real hardware (rc.4.5 exams) | guide/exec/judge retry, events, WebUI settings |
| Local providers + Bearer key | ✅ mock HTTP integration | ✅ Ollama on GPU (all rc.4 retests); other servers untested | Ollama native and `/v1`; llama.cpp/NInfer/LM Studio/vLLM/OpenAI-compatible have mock coverage only |
| Project workspace / `.featheagent` | ✅ automation | ✅ v1.1.9 real hardware | path de-duplication, S3 writes |
| TUI interaction | ✅ PTY | ✅ v1.1.9 real hardware | Markdown, `/stop`, `/settings` |
| WebUI | ✅ browser | ✅ v1.1.9 real hardware | Markdown, icon, idle WebSocket retest (Linux) |
| Keyless local web search | ✅ tested | ✅ v1.1.9 real hardware | Bing/Baidu/China News fallback, `web.search` second pass |
| S3 tool levels | ✅ 4/5 | ✅ 4/5 (v1.1.9) | zero real failures; script still needs real Ollama |
| In-turn steer / `/compact` | ⚠️ unit-tested, not two-turn tested | ⚠️ scenario not built | explicitly unverified in v1.1.9 report |
| DeepSeek paid search | ❌ not called | ❌ not called | requires an API key, billed per successful request |
| High DPI / Chinese rendering | ⚠️ normal DPI | ❌ untested | Windows high-DPI retest pending |
| Network drive / sync drive / 24h soak | ❌ untested | ❌ untested | not used as a release conclusion |
| macOS / arm64 | ❌ unsupported | ❌ unsupported | no artifacts |

## Quick start (Linux x64)

Requires Rust 1.80+; no other runtime dependency.

```bash
scripts/build-linux.sh                                  # version gate + --locked build
./target/release/featheragent serve --root .            # kernel + UDS
./target/release/featheragent-tui --root .              # TUI (second terminal)
./target/release/featheragent-webui --root . --app      # WebUI (Chromium --app window)
```

Factory plugins live in `plugins/`: `provider-mock`, `provider-ollama`, `provider-llamacpp`, `provider-ninfer`, `provider-lmstudio`, `provider-vllm`, generic `provider-openai`, `review-gate`, `tool`, `storage`, `search`, and the local knowledge base `kb`. `serve` scans `<install root>/plugins` and defaults to `provider-mock`. To use real Ollama: start `ollama serve`, then `serve --provider provider-ollama --model qwen2.5:7b`. Ollama native `/api/*` and `/v1` base URLs are both accepted; llama.cpp/NInfer/LM Studio/vLLM use their OpenAI-compatible `/v1` endpoints and the base URL is normalized automatically.

The Chinese executables are the default. Every top-level binary also has an English edition selected by the `-en` filename suffix (`featheragent-en`, `featheragent-tui-en`, `featheragent-webui-en`, `feather-plugin-en`, `feather-storage-en`); there is no `--lang` switch. The English TUI and WebUI carry their own runtime strings and assets, the plugin/storage `-en` builds are protocol-only aliases, and the Chinese editions keep their previous behaviour. The kernel itself is language-neutral, while the documentation remains available in English and Chinese.

The WebUI **Settings** page and TUI `/settings` switch provider, model, temperature, context parameters, workspace, and an optional Bearer API key. The key is sent only to the selected provider and stored locally in `config.json`. The WebUI **Plugins** page and TUI `/plugins` install/enable/disable plugins; each registered plugin gets a settings-sidebar page. The model dropdown lists everything returned by `provider.models`; saving applies it through `config.set`. `serve` prints a banner and writes `runtime/ipc/starting` / `ready`; if startup is slow, `chat` reports "kernel not ready (starting)".

**File attachments.** WebUI has a `+` button that opens the native file picker; TUI accepts `@<path>` (quote paths with spaces as `@"..."`). The front end verifies that the file exists, then calls `file.prepare` / `file.attach`; the kernel rechecks existence and, when the file is outside the install root, copies it into `workspace/default/uploads/`. The path sent to the model is always the kernel-returned path, not the browser's or the original outside path. Uploaded bytes are capped at 8 MiB and travel over HTTP RPC (base64), with a 12 MiB request limit. Search/news/fetch results are also written to `workspace/<project>/.featheagent/search/<timestamp>-<tool>.json`, and the tool result carries an `artifact` path.

Package the three Linux artifacts with `scripts/package.sh`; output is `dist/*.tar.gz` plus `sha256` and a manifest. The kernel size gate (≤ 8 MiB) is asserted by the script.

At runtime the install root gets `data/`, `workspace/`, and `runtime/`. Use `--data/--workspace/--runtime` to relocate them, or point `workspace_root` outside the install directory in Settings (restart `serve` to apply). `workspace_root` is a **project container**: each direct child directory is a workspace with its own `.featheagent/` (`worklog.md` / `memory.md` / `README.md`). The kernel appends real UTC time, goal, and tools to worklog at turn end; models never write the timestamp. During a running turn, `/stop` aborts and preserves context, plain text becomes `chat.inject` steering, and `/compact` compresses old context. In the TUI, ↑↓ scrolls the conversation and Esc returns to the session list; ←/→/Home/End edit input; CJK cursor width is display-width aware.  Local web search is the default `search` plugin (`search_provider=local`) and needs no API key; Settings can switch to DeepSeek or disable search.

**Plugin TUI commands and the local knowledge base (rc.5.1, retained in rc.5.2).** A plugin manifest may declare `tui_commands` (`name`/`usage`/`description`); the TUI discovers them through `plugin.commands`, lists them in `/help`, and forwards unmatched slash commands through `plugin.command` to the declaring plugin's `tui.command` method. The built-in `kb` plugin is disabled by default. Enable it, choose a dedicated embedding model (not the chat model), then use `/kb-add <path>`, `/kb-remove`, `/kb-list`, `/kb-search` and `/kb-stats`. While enabled, the model also gets a `kb.search` tool; disabling the plugin removes it from the tool list. The WebUI plugin page now has a **Plugin commands** panel: choose a local file to upload it into the current project and call `/kb-add`, or run `/kb-list`, `/kb-search`, `/kb-remove` and `/kb-stats` without opening the TUI. Files must be UTF-8 text inside the current project workspace (8 MiB/file, 4,000 chunks/file, 20,000 chunks/library); the index lives in `data/knowledge-base/index.json` and is owned by the plugin, and its model/dimension are pinned. rc.5.2 keeps this panel and makes enabling the plugin start and handshake the process before reporting success.

## Quick start (Windows x64 test package)

Unzip `FeatherAgent-1.2.1-rc.5.2-windows-x64.zip` into a writable directory (not `Program Files`). `featheragent version` prints `1.2.1-rc.5.2`; the package carries the plugin TUI-command relay and the disabled-by-default `kb` plugin. Then:

```powershell
.\featheragent.exe help                       # Chinese command table
.\featheragent-en.exe help                    # English command table
.\featheragent.exe serve --root .
.\featheragent-tui.exe --root .              # Chinese TUI (second terminal)
.\featheragent-tui-en.exe --root .           # English TUI
.\featheragent-webui.exe --root . --app        # Chinese WebUI (finds Chrome/Edge)
.\featheragent-webui-en.exe --root . --app     # English WebUI
.\featheragent.exe chat --root . --text "hello"   # script channel without TUI/WebUI
```

The ten exes depend only on Windows system DLLs (no VC++ runtime, no MinGW runtime). `serve` prints a banner immediately; first launch can take 1–2 minutes while antivirus scans plugin binaries and prints `[init]` progress. If `runtime\ipc\ready` is absent, `chat` reports "kernel not ready (starting)" rather than a channel failure. Build: `scripts/build-windows.sh` (mingw-w64 + `x86_64-pc-windows-gnu` + static CRT); package: `scripts/package-windows.sh`. See [Windows Test Guide](docs/Windows-Test-Guide.md) ([中文](docs/Windows测试说明.zh-CN.md)).

## Platform gate differences (v1.2.1-rc.5.2)

| Gate | Linux | Windows | Notes |
|---|---|---|---|
| Warm in-process startup P50 | < 20 ms | **< 100 ms** | same install root, 1 warm-up discarded + 5 samples |
| Cold spawn → socket P50 | < 100 ms | **< 250 ms** | real `serve` child process; Windows includes DLL load and real-time protection |
| Event write P95 | < 100 µs | **< 10 ms strict; 10–20 ms advisory** | NTFS `FlushFileBuffers` + real-time protection; edge jitter is advisory, above 20 ms still fails; a medium/low host also reports `advisory` even when raw is inside the strict limit |
| Kernel size | ≤ 8 MB | ≤ 8 MB | shared |
| Idle RSS | ≤ 15 MB | ≤ 15 MB | shared |
| Context assembly P95 | < 30 ms | < 30 ms | shared |
| RPC P95 | < 1 ms | < 1 ms | shared |

`bench --json` returns four top-level objects: `metrics`, `gates`, `diagnostics`, and `advisory_gates`. **`gates` contains boolean verdicts only** (`binary_le_8mb`, `rss_le_15mb`, `assemble_p95_lt_30ms`, `rpc_p95_lt_1ms`, `metrics_consistent`, `boot_lt_*`, `cold_spawn_lt_*`, `write_p95_lt_*`), so counting `false` values is safe. `diagnostics` carries `platform`, `boot_gate_raw/status/trusted`, `write_gate_raw/status`, `reliability`, `boot_mode`, `boot_limit_ms`, `cold_spawn_mode`, `cold_spawn_limit_ms`, and `write_limit_us`; scripts that read the write-gate status must use `diagnostics`, not `gates`. `metrics.env` carries `mem_load_pct`, `cpu_load_pct`, `cpu_load_source` and a `note` when memory or CPU is above 85%. `reliability` takes the worse of memory and CPU (≥70% medium, ≥85% low). Windows is not hard-coded as a failure. `boot_gate_status` / `write_gate_status` follow the same three-state rule: `fail` = gate false; `pass` = gate true + `reliability` high + raw true; `advisory` = gate true but not pass (medium/low host, or Windows write edge margin). `*_gate_raw` always keeps the raw result; `advisory` is not a failure and a `true` gate is not automatically `pass`.

## Contributing and license

- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md) ([中文](CONTRIBUTING.zh-CN.md))
- Security: [SECURITY.md](SECURITY.md) ([中文](SECURITY.zh-CN.md))
- Code of Conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) ([中文](CODE_OF_CONDUCT.zh-CN.md))
- Branch protection: [main and version121-IV rules](.github/BRANCH_PROTECTION.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md) ([中文](CHANGELOG.zh-CN.md))
- Local CI: [scripts/ci.sh](scripts/ci.sh) (`--with-windows` adds cross-compilation)
- License: [MIT](LICENSE)

## Documentation

- **[Troubleshooting Guide](docs/Troubleshooting.md)** — evidence to collect, signal table, the `state=idle` + no `chat.finished` backend-stall signature (N60), FAQ and what not to report ([中文](docs/排查手册.zh-CN.md))
- **[Architecture Design v1.1](docs/Architecture-Design-v1.1.md)** — v1.1 design baseline: v1.0 → v1.1 changes, erratum R1, technology inventory, roadmap, risks; current implementation state lives in this README and the Verification Report ([中文](docs/FeatherAgent架构设计文档-v1.1.zh-CN.md))
- **[Verification Report](docs/Verification-Report.md)** — test matrix, measured gate numbers, fixed defects, untested items and deviations ([中文](docs/验证报告.zh-CN.md))
- **[Frontend Contract · Wire Format](docs/Wire-Format.md)** — 4-byte little-endian length + MsgPack/JSON, endpoint discovery, handshake order, error codes ([中文](docs/前端契约-WireFormat.zh-CN.md))
- **[v1.2.1-rc.5.2 Changes](docs/v1.2.1-rc.5.2-Changes.md)** — N68: `plugin.enable` now starts the plugin and completes the `initialize` handshake before returning `enabled:true`; failures roll back and return an error. rc.5.1 fixes and the WebUI knowledge-base panel are retained ([中文](docs/v1.2.1-rc.5.2-变更说明.zh-CN.md))
- **[v1.2.1-rc.5.1 Changes](docs/v1.2.1-rc.5.1-Changes.md)** — N61 crash isolation and automatic restart, N62 empty-model preflight, N63 independent embedding timeout, N64 string-only `args`, N66 explicit disable, default-valued plugin settings, and the WebUI knowledge-base upload/command panel ([中文](docs/v1.2.1-rc.5.1-变更说明.zh-CN.md))
- **[v1.2.1-rc.5 Changes](docs/v1.2.1-rc.5-Changes.md)** — plugin-declared TUI commands relayed by the kernel, the built-in local vector knowledge base `kb` with a dedicated embedding model, `/kb-add|remove|list|search|stats`, and a `kb.search` tool exposed only while the plugin is enabled ([中文](docs/v1.2.1-rc.5-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.11 Changes](docs/v1.2.1-rc.4.11-Changes.md)** — N59: after a tool-format retry, the third failure could switch wording (e.g. a truncated reply) and miss the blocked-turn fallback; the fallback now also fires when the turn already retried tool formatting, so a denied read always ends with a written explanation and `ok`. The rc.4.10H retest (82 samples) confirms the N58 chain via the mock fixture and the full N58 shape on hardware, with 1/82 unclassified ([中文](docs/v1.2.1-rc.4.11-变更说明.zh-CN.md)); previous entries: [rc.4.10H](docs/v1.2.1-rc.4.10H-Changes.md), [rc.4.F](docs/v1.2.1-rc.4.F-Changes.md) — N58: a denied read followed by two malformed tool calls ended `failed` with `finish=tool_calls` and no text; the blocked-turn fallback now also covers tool-format errors, and the rc.4.F retest is archived (N55 4/5 at the corrected bar, N57 with zero files outside the workspace, N54/N53/N51/N48/N50/N42 clean) ([中文](docs/v1.2.1-rc.4.10H-变更说明.zh-CN.md)); previous entries: [rc.4.F](docs/v1.2.1-rc.4.F-Changes.md), [rc.4.E](docs/v1.2.1-rc.4.E-Changes.md) — documentation-only: the handoff checklist no longer requires `blocked_fallback` on every blocked turn (it fires only when the model still returns nothing), and the rc.4.E retest itself is archived — 3/3 escape prompts answered with `status:ok`, N57 blocked with zero files outside the workspace, N54/N53/N51/N48/N50/N42 clean ([中文](docs/v1.2.1-rc.4.F-变更说明.zh-CN.md)); the previous entry is [rc.4.E](docs/v1.2.1-rc.4.E-Changes.md) — a fully blocked turn now always ends with a written explanation (N55), `..` traversal can no longer write outside the workspace (N57), and the `tool.result` / `tool.error` split is documented (N56); the rc.4.D report and a ten-row handoff CSV are archived ([中文](docs/v1.2.1-rc.4.E-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.C Changes](docs/v1.2.1-rc.4.C-Changes.md)** — documents the three-state `pass` / `advisory` / `fail` gate status semantics; the rc.4.B Windows retest passed S1–S4 plus N42 5/5 and small-a, and the report plus handoff CSV are archived ([中文](docs/v1.2.1-rc.4.C-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.B Changes](docs/v1.2.1-rc.4.B-Changes.md)** — `tool.fs.list` now returns an explicit `root:"workspace"` alongside its root-relative `path`; rc.4.A Windows real-hardware confirms N47/N48/N50; N52 stays observation-only; and the rc.4.A report plus handoff CSV are archived ([中文](docs/v1.2.1-rc.4.B-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.A Changes](docs/v1.2.1-rc.4.A-Changes.md)** — `tool.fs.list` registered as a real read-only tool, empty-name tool calls corrected and circuit-broken, no model capability probing, file-read prompt guidance, and the rc.4.9 tool comparison/report archive ([中文](docs/v1.2.1-rc.4.A-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.9 Changes](docs/v1.2.1-rc.4.9-Changes.md)** — empty judge evidence retried as an invalid vote, malformed XML tails downgraded to a warning, verify-or-trust math guidance, and the rc.4.8 report/targeted CSV archive ([中文](docs/v1.2.1-rc.4.9-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.8 Changes](docs/v1.2.1-rc.4.8-Changes.md)** — broader formula variants and step-level ML10 scoring, run-id isolation for force-killed turns, and the rc.4.7 report/CSV archive ([中文](docs/v1.2.1-rc.4.8-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.7 Changes](docs/v1.2.1-rc.4.7-Changes.md)** — judge evidence threshold for Chinese/English, permission-denial hint, math completeness prompt, and the two new math papers ([中文](docs/v1.2.1-rc.4.7-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.6 Changes](docs/v1.2.1-rc.4.6-Changes.md)** — tolerant review JSON for Windows paths, configurable output cap and `finish=length` detection, boolean-only `bench` gates with `diagnostics`, CPU-aware reliability, and the generator/parser/Web-bundle refactor ([中文](docs/v1.2.1-rc.4.6-变更说明.zh-CN.md))
- **[Code-Accumulation Audit v1.2.1-rc.4.6](docs/Code-Audit-v1.2.1-rc.4.6.md)** — five evidence-backed debt points, the earlier working shapes used as baselines, what was refactored this round and what was deliberately left alone ([中文](docs/代码堆积审计-v1.2.1-rc.4.6.zh-CN.md))
- **[v1.2.1-rc.4.5 Changes](docs/v1.2.1-rc.4.5-Changes.md)** — write-file tasks skip hard criteria and go fully to the judge, the Windows write gate becomes advisory at the edge, L17 recognises bold numbering, and the rc.4.4 report plus five exam papers are archived ([中文](docs/v1.2.1-rc.4.5-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.4 Changes](docs/v1.2.1-rc.4.4-Changes.md)** — bench stop/join deadlines and temp-dir cleanup, file-task review routed to the judge, XML open-tag recovery, comparison-axis coverage, and TUI overscroll clamping ([中文](docs/v1.2.1-rc.4.4-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.3 Changes](docs/v1.2.1-rc.4.3-Changes.md)** — one-shot IPC probe for cold spawn, code-vs-file output prompt, comparison-axis coverage, write-task review evidence, and the curated model-report archive ([中文](docs/v1.2.1-rc.4.3-变更说明.zh-CN.md))
- **[Model Test Reports](docs/model-test-reports/README.md)** — twenty-four curated Windows real-machine reports with reusable local-model data, plus extracted CSVs and eight reusable exam papers ([中文](docs/model-test-reports/README.zh-CN.md))
- **[v1.2.1-rc.4.2 Changes](docs/v1.2.1-rc.4.2-Changes.md)** — XML-style tool-call recovery, bench RPC connect retries on Windows, `advisory_gates` separation, and concise-vs-complete prompt wording ([中文](docs/v1.2.1-rc.4.2-变更说明.zh-CN.md))
- **[v1.2.1-rc.4.1 Changes](docs/v1.2.1-rc.4.1-Changes.md)** — path/file `must_include` exemption, plain-text tool-call recovery and alias normalization, auditable `data/web-artifacts` copies, and `rubric-final` artifacts; documents the 4B long-flow boundary ([中文](docs/v1.2.1-rc.4.1-变更说明.zh-CN.md))
- **[v1.2.1-rc.4 Changes](docs/v1.2.1-rc.4-Changes.md)** — `must_include` match modes, subjective/banned-word validation, unique bench temp dirs with structured errors, reliability-aware boot gate, duplicate tool-call suppression, search-result artifacts, and WebUI/TUI file attachments ([中文](docs/v1.2.1-rc.4-变更说明.zh-CN.md))
- **[v1.2.1-rc.3.6 Changes](docs/v1.2.1-rc.3.6-Changes.md)** — term-only `must_include` with word-term matching, a self-sorting percentile and consistent bench P50/P90, empty/tool-format retries with correction, fixture `must_not_include` item dropping, and English editions of all top-level binaries ([中文](docs/v1.2.1-rc.3.6-变更说明.zh-CN.md))
- **[v1.2.1-rc.3.5 Changes](docs/v1.2.1-rc.3.5-Changes.md)** — placeholder-meta items are dropped instead of copied, subjective criteria are advisory and stay out of the judge, array `must_include`, and a stronger S3 t6 tool-call prompt ([中文](docs/v1.2.1-rc.3.5-变更说明.zh-CN.md))
- **[v1.2.1-rc.3.4 Changes](docs/v1.2.1-rc.3.4-Changes.md)** — guide schema placeholders and validation (no copied `REVIEW-FINAL`), feedback that no longer echoes the literal phrase, and guide/judge artifacts recorded under `data/review-artifacts` ([中文](docs/v1.2.1-rc.3.4-变更说明.zh-CN.md))
- **[v1.2.1-rc.3.3 Changes](docs/v1.2.1-rc.3.3-Changes.md)** — criterion routing (hard/negative/count/regex to hardcheck; only description items to judge), regex criteria, missing-item reinjection, serial majority voting, warm P90/sample count, memory-load reliability note ([中文](docs/v1.2.1-rc.3.3-变更说明.zh-CN.md))
- **[v1.2.1-rc.3.2 Changes](docs/v1.2.1-rc.3.2-Changes.md)** — `min_points` soft fallback with `review.warn` + judge review, Chinese semicolon/bold-heading point counting, feedback labels `〔1〕` instead of bare `c1:` ids, bench `metrics.env` fingerprint ([中文](docs/v1.2.1-rc.3.2-变更说明.zh-CN.md))
- **[v1.2.1-rc.3.1 Changes](docs/v1.2.1-rc.3.1-Changes.md)** — guide schema + error reinjection + tolerant judge-only rubric with `review.warn`, model-name dropdowns from `provider.models`, Enter-saves-anywhere on the TUI plugin page, full command in permission prompts, display name **FeatherAgent** ([中文](docs/v1.2.1-rc.3.1-变更说明.zh-CN.md))
- **[v1.2.1-rc.3 Changes](docs/v1.2.1-rc.3-Changes.md)** — plugin-declared settings (`manifest.settings` + `plugin.settings`), generic TUI/WebUI forms, phrase-only rubrics with four criterion kinds, answer-verbatim judge evidence, unknown-tool correction ([中文](docs/v1.2.1-rc.3-变更说明.zh-CN.md))
- **[v1.2.1-rc.2.1 Changes](docs/v1.2.1-rc.2.1-Changes.md)** — Ollama `/api/tags` model list, TUI review-gate settings, literal rubric/hardcheck, judge retry, `chat.finished` status ([中文](docs/v1.2.1-rc.2.1-变更说明.zh-CN.md))
- **[v1.2.1-rc.2 Changes](docs/v1.2.1-rc.2-Changes.md)** — provider empty-body fix, review temperature validation, effective-config banner ([中文](docs/v1.2.1-rc.2-变更说明.zh-CN.md))
- **[v1.2.1-rc.1 Changes](docs/v1.2.1-rc.1-Changes.md)** — R1 warm/cold split, review-gate, local providers, API keys, tests ([中文](docs/v1.2.1-rc.1-变更说明.zh-CN.md))
- **[v1.2.0-rc.1 Changes](docs/v1.2.0-rc.1-Changes.md)** — Q1/Q2, dual-platform version/build alignment, MIT and public-repository materials, platform matrix ([中文](docs/v1.2.0-rc.1-变更说明.zh-CN.md))

Historical Windows retest notes are Chinese-only and use the `.zh-CN.md` suffix:

- [v1.1.9](docs/v1.1.9-Windows修复说明.zh-CN.md), [v1.1.8](docs/v1.1.8-Windows修复说明.zh-CN.md), [v1.1.7](docs/v1.1.7-Windows修复说明.zh-CN.md), [v1.1.6](docs/v1.1.6-Windows修复说明.zh-CN.md), [v1.1.5](docs/v1.1.5-Windows修复说明.zh-CN.md), [v1.1.4](docs/v1.1.4-Windows修复说明.zh-CN.md), [v1.1.3](docs/v1.1.3-Windows修复说明.zh-CN.md), [v1.1.2](docs/v1.1.2-Windows修复说明.zh-CN.md)

> Every target number in the docs must be measured through a spike or phase gate before it is written down; untested numbers are not published.

## Status

`v1.2.1-rc.5.2` is the `main` hardening release for plugin enablement. N68: `plugin.enable {enabled:true}` now resolves the runtime spec, spawns the plugin if needed, and completes the `initialize` handshake before returning `enabled:true`; a failed start rolls back the registry and returns `ERR_INTERNAL` instead of a false success. All rc.5.1 work is retained: N61–N67, `kb.timeout_secs`, default-valued plugin settings, and the WebUI knowledge-base upload/command panel. The 1.2.1-IV official line does not include these features. Linux: **245 tests, 244 passed, 1 ignored**; release bench **8/8**, kernel **2,626,720 B**. Windows package and Wine results are in the Verification Report; N68 still needs a Windows-hardware rerun.

`v1.2.1-rc.5.1` is the previous `main` hardening release for the rc.5 local knowledge base. It keeps plugin-declared TUI commands (`manifest.tui_commands`, `plugin.commands` / `plugin.command`, plugin method `tui.command`) and the built-in `kb` plugin, and adds crash isolation/automatic restart, an independent embedding timeout, default-valued plugin settings, string-only `plugin.command.args`, explicit `plugin.enable {enabled:false}`, and WebUI knowledge-base upload/commands. The 1.2.1-IV official line does not include these features. Linux: **244 tests, 243 passed, 1 ignored**; release bench **8/8**, kernel **2,626,400 B**. Full numbers are in the rc.5.1 change notes and Verification Report.

`v1.2.1-rc.4.11` was confirmed on Windows hardware and is the code behind the **1.2.1-IV** official line (`version121-IV` branch, release `ov1.2.1-IV`). The retest ran both mock fixtures — `N58_BAD_FORMAT` (XML error) and `N58_MIXED_ERR` (`finish=length`) — each ending `tool_format` ×2 → `blocked_fallback` → `ok`, then eight real samples that all finished `ok` (4 of them recovering from a denied read). A separate 180 s stall was traced to Ollama, not the kernel; that signature is documented in the Troubleshooting Guide as N60.

`v1.2.1-rc.4.11` closes the wording-dependent hole left by N58. The rc.4.10H retest ran the N55 prompt **82 times**: about 14 runs hit malformed tool calls, 12–13 of those recovered to `ok` with a written answer — including the full N58 shape (two malformed calls plus a denied read) at 662 characters — while one run still ended `failed` with `finish=tool_calls`, zero text and no `blocked_fallback`, its events not captured. A third attempt can fail with a different message (a truncated `finish=length` reply, for example), which the old string match ignored. The fallback now also fires when the turn already recorded a `tool_format` retry, so a turn with a blocked tool can no longer end silent because of wording. The guard remains inside blocked turns: a malformed call with no blocked tool still fails, and N48's empty-name breaker is untouched. New fixture `N58_MIXED_ERR` plus integration test `blocked_turn_survives_wording_change_after_format_retries` pin the path. Linux: 233 tests, 232 passed, 1 ignored.

`v1.2.1-rc.4.10H` fixes N58 from the rc.4.F retest. With a denied file read already in the turn, two malformed tool calls made the model end `finish=tool_calls` with no text, and the turn failed — the N55 fallback only matched replies with no tool calls at all. The `Err` arm now also treats a tool-format failure as a blocked turn when blocked tools exist: it writes `无法完成这次访问：…`, records `model.retry(reason="blocked_fallback", error=…)` and finishes `ok`. A malformed call with no blocked tool still fails, keeping model-capability failures distinct from permission dead ends. The rc.4.F retest behind this: N55 4/5 at the corrected bar (598/174/352/442 chars; run 1 was the N58 failure), N57 denied with zero files outside the workspace, N54/N53/N51/N48/N50/N42 clean. Linux: 232 tests, 231 passed, 1 ignored.

`v1.2.1-rc.4.F` is a documentation release. The rc.4.E retest confirmed N55 and N57 on hardware and found one wording error, N57b: the handoff checklist demanded `blocked_fallback` on every blocked turn, but the kernel emits it only when the model still returns no text. The guides now pass N55 on "non-empty answer + `status:"ok"`" and label the fallback conditional. The retest itself: three escape prompts without `tool.shell` all answered (456/148/326 chars, `finish:"stop"`, `status:"ok"`; the first survived `empty` and `tool_format` retries), the traversal write to `../../escaped/pwned.txt` was rejected and no `escaped` directory or `pwned.txt` appeared anywhere, N54 still reports `workspace/t9-missing.txt 不存在` without a drive letter, N53 read `advisory`/raw-true for both gates under `reliability=low`, and N51/N48/N50 (two reads before answering)/N42 5/5 regressed clean. Linux: 231 tests, 230 passed, 1 ignored.

`v1.2.1-rc.4.E` handles N55 from the rc.4.D Windows retest, plus the path-guard hole N57 found while reproducing it and the documentation gap N56. When every route to a piece of data is blocked (path escape plus a denied `tool.shell`), a small model can return nothing; the kernel now injects a `[工具受阻]` note that forbids re-routing the same access through another tool, and if the final reply is still empty it writes the explanation itself (`无法完成这次访问：…`), records `model.retry(reason="blocked_fallback")` and finishes `ok`. The same fallback covers an exhausted `空响应` retry chain, which previously ended the turn as `failed` with no output. Separately, `safe_path` now normalizes `.`/`..` lexically before the containment check and re-checks the real parent, because a traversal whose parent did not exist could pass `starts_with` and let `tool.fs.write` create files outside the workspace; both the read and the write branch now return `路径越界：不允许访问项目工作区外的路径` on Linux and under Wine. Both Wire Format documents state that `tool.result` means "execution finished" and that failures are `tool.error` / `tool.failed`. The rc.4.D retest confirmed N54 on both branches and N53's `advisory` under `reliability=medium`, with N51/N48/N50/N42 5/5 and small-b 20.0/22 vs 20.0/22 in 141 s vs 273 s. Linux: 231 tests, 230 passed, 1 ignored.

`v1.2.1-rc.4.D` fixes N54 from the rc.4.C Windows quick check. File-tool failures no longer interpolate the host absolute path: `tool.fs.read` on a missing file now reports `workspace/default/t5-missing.txt 不存在`, `tool.fs.list` reports `workspace/<path> 不存在`, and path escapes say `路径越界：不允许访问项目工作区外的路径` without echoing the canonical target. The N53 words also become an explicit decision table: `fail` = gate false; `pass` = gate true + reliability high + raw true; `advisory` = gate true but not pass. `write_gate_status` now follows the same trust rule as boot, so a medium/low host reports `advisory` even with `write_gate_raw:true`; `gates`, limits and raw values are unchanged. The rc.4.C report passed version/serve ready, N53, N51/N48/N50, N42 5/5 and S4 8/8; its only new finding was N54. Linux: 224 tests, 223 passed, 1 ignored.

`v1.2.1-rc.4.C` was the documentation-and-version release that introduced the three-state `boot_gate_status` / `write_gate_status` labels. The decision table was finalized in rc.4.D; in rc.4.C a medium/low host could still show `write_gate_status:"pass"` when the raw write value was inside the strict limit. `*_gate_raw` keeps the raw result; `advisory` is not a failure and a `true` gate is not automatically `pass`. The rc.4.B Windows retest passed N51/N48/N50, S4 8/8 gates and N42 5/5; small-a was 18.0/20 vs 10.0/20 in 120 s vs 346 s. Linux: 223 tests, 222 passed, 1 ignored.

`v1.2.1-rc.4.B` handles N51 from the rc.4.A Windows retest. `tool.fs.list` now returns `root:"workspace"` alongside its existing root-relative `path` (`.` is the root, `sub` is a child), so a model can reconstruct `workspace/sub` without seeing the host install path. The result field is additive; path resolution is unchanged. The same retest confirms N47/N48/N50 on real Windows hardware; N52's redundant follow-up questions are observation-only. Linux: 223 tests, 222 passed, 1 ignored; the existing list tests now assert the root label.

`v1.2.1-rc.4.A` handles N47 and N48 from the rc.4.9 tool mini-paper. `tool.fs.list` had never been registered: it now has a schema, plugin capability/implementation, `Safe` governance registration and prompt guidance, lists one workspace directory level, returns `name`/`kind`/`bytes`, caps at 200 entries and rejects path escape. Empty-name tool calls no longer execute: the first two emit `model.retry(reason=empty_tool_name)` with a correction injected into context, and the third ends the turn with `chat.finished(status=failed)` instead of looping to a 140–180 s timeout. N49 follows the report and adds no model capability probing; N50 only adds prompt guidance that file content, file existence and directory contents must be checked with a file tool. Linux: 223 tests, 222 passed, 1 ignored; two integration regressions cover `tool.fs.list` and the empty-name breaker.

`v1.2.1-rc.4.9` handles N43–N45 from the rc.4.8 retest. Empty judge evidence is now a distinct invalid vote with a three-attempt budget and a retry note that says it is not a failed criterion. When the body is already generated and only the trailing pseudo-XML marker is malformed, the provider keeps the body, emits `review.warn`, and sends the full `text` in `done`, so the round no longer fails. The math/proof prompt now says “either call the tool and wait, or trust the derivation you already have” and forbids negating a correct result through an unexecuted check. N46 gets pacing guidance but no hard length gate. Linux: 217 tests, 216 passed, 1 ignored; two new integration regressions cover empty evidence and the XML tail.

`v1.2.1-rc.4.8` handles N40–N42 from the rc.4.7 retest. ML02 now accepts LaTeX/Unicode/ζ variants (`\dfrac`, `\zeta(2)`, `π²/6`, `(π^2)/6`, reversed products) and ML10 is scored in four steps: substitution, expansion, reduction/double angle and `π/16`. N42 was reproduced on rc.4.7 (1/5 runs delivered the old `stopped` finish to the next client) and is fixed with per-`chat.send` run ids: stale turns exit silently, disconnect invalidates the old run, `session.create` cleans the old holder, and the CLI filters `chat.finished` by `run`; rc.4.8 passed 5/5 kill/reconnect cycles. The rc.4.7 retest also confirmed N37's practical gain (math small 19.5→21.5, large 40.7→41.6, FA time 126 s/446 s with `tool.shell` allowed) and N38's recovery (MS2 37→729, ML02 109→1568 characters); N36 still needs a clean-environment retest. Scoring remains regex coverage, not numeric equivalence.

`v1.2.1-rc.4.7` fixes N36–N39 from the rc.4.6 retest. Judge evidence now passes on six CJK characters, three English words, or a ten-character identifier, so the nine-character `三条要点已写入文件` no longer degrades a write task. A denied tool result carries a `hint` telling the model not to retry and to finish in prose, and the system prompt requires full derivations for math/proof tasks. The public paper library adds `math-small` (8 questions / 25 points) and `math-large` (20 / 56); rc.4.6 scored 19.5/25 and 40.7/56 for FA vs 16.5/25 and 31.7/56 bare. N37 remains a harness prerequisite (allow `tool.shell` when sympy is expected); N38 is prompt-mitigated and still needs a real-model retest; N39 is a scoring-coverage limitation.

`v1.2.1-rc.4.6` fixes N32–N35 from the rc.4.5 retest and removes five structural debt points found by a code audit. Judge output now tolerates Windows-path backslashes in JSON (standard parse first, then a string-local repair pass) and evidence paths use `/`; `Config.max_output` (default 2048) replaces the hard-coded 512 output caps and is sent as `num_predict` / `max_tokens`, while `finish=length` is surfaced as `truncated` and fails a review role. `bench --json` `gates` is boolean-only and all status/raw/threshold fields move to `diagnostics`; `reliability` now takes the worse of memory and CPU. The review parser was extracted to `src/review.rs`, the Chinese/English Rust UI generator was rebuilt from the rc.3.6 baseline, and the English WebUI is a checked independent bundle. N32/N33/N35 were confirmed by the rc.4.6 real-hardware retest.

`v1.2.1-rc.4.5` fixes N29–N31 from the rc.4.4 retest. Explicit write-file tasks no longer require guide hard criteria: all criteria go to the judge, `parse_rubric` strips `must_include`/`min_points`/`pattern` and similar deterministic keys when `file_task` is true, and `must_include:["-"]` no longer trips the two-character term rule; `review_prepare` no longer retries a write-file task for having zero hard items. On Windows the write gate marks 10–20 ms edge jitter as `advisory` with `write_gate_raw` preserved, while above 20 ms still fails; Linux stays strict at 100 µs. The L17 test scorer now recognises `**1.**` bold numbering. rc.4.5 adds one unit test and turns the `REVIEW_WRITE` fixture into the N29 bad-symbol hard-key case.

`v1.2.1-rc.4.4` fixes the five findings from the rc.4.3 retest plus a TUI overscroll bug. `Server::stop` now retries its named-pipe wake connection for a 3-second budget and bench joins with a 5-second deadline instead of hanging; bench temp dirs are removed through a `Drop` guard and stale `fa-bench-*` dirs older than 24 hours are cleaned at startup. Explicit write-file tasks route all guide criteria to the judge, carry `tool.fs.write path=... status=success` plus the file body as evidence, and no longer fail because the final answer does not repeat guide-invented words; a successful write followed by malformed XML falls back to a deterministic written-path answer. XML function open tags missing `>` are recovered, comparison answers must cover each requested axis, and both TUIs clamp `chat_scroll` at the top so overscroll no longer delays the next Down. N23–N27 still need real-hardware confirmation; N28 is a test-scorer limitation.

`v1.2.1-rc.4.3` fixes the four findings from the rc.4.2 retest. `serve` now uses a one-shot `ipc::try_connect` for its existing-kernel probe, so a clean install root no longer waits the 3-second pipe retry before starting; normal clients keep the bounded retry. Code/text/plan/translation answers stay in the response unless the user explicitly asks to save or write a file. List and comparison answers map their first-level items to the requested axes, covering performance/overhead when no axes are given. For explicit write-file tasks, review-gate receives the successful write path and content as labelled evidence and checks the file rather than demanding a verbatim answer; the prompt also stops repeated post-write reads. N15–N18 were confirmed by the rc.4.2 retest.

`v1.2.1-rc.4.2` fixes the four findings from the rc.4.1 retest. XML-style function/parameter tool calls are recovered by the context parser, and the Ollama provider salvages a parsed call from an accumulated stream instead of failing the whole turn. Bench creates its RPC directory explicitly and retries the Windows named-pipe connect across the pipe-creation window; `boot_gate_trusted` moves to `advisory_gates` so a low-reliability host is not counted as a failed release gate. The system prompt now distinguishes default brevity from list/compare/enumerate tasks, where every required point must be covered. N10, N12 and N13 were confirmed on real hardware; N15–N18 still need the next Windows retest.

`v1.2.1-rc.4` fixes the five findings from the rc.3.6 retest and adds the attachment/search-artifact features. `must_include` now supports `match: any|all|min`; a multi-term item defaults to `min` with `ceil(n/2)` matches, and hardcheck reports how many requirements were covered. Subjective criteria may not use `must_not_include`, and a banned word that appears in the user input rejects the guide. Bench uses a unique temp directory per run and returns `artifact_missing` / `bench_failed` JSON on error; when `reliability` is not `high`, the boot gate is `advisory` with `boot_gate_raw` preserved. Identical tool calls in one model reply are de-duplicated, and every `tool.call` carries `attempt` and `call_index`. Search/news/fetch results are persisted as JSON artifacts; WebUI/TUI attachments are copied to the default workspace when outside the install root.

`v1.2.1-rc.3.6` fixes the four findings from the rc.3.5 retest and adds English editions of every top-level binary. `must_include` is now term-only (2–12 characters, no concept words or sentences such as `和/与/及/是/的`), and hardcheck requires each whitespace/punctuation-separated term rather than one literal substring; a conceptual phrase is rejected at guide time and retried. `percentile` sorts its own samples, bench computes P50/P90 once, and JSON/gates expose `boot_percentiles_consistent` / `metrics_consistent`. Empty responses get two temperature retries and malformed Ollama tool calls get two retries plus a JSON-format correction, each emitted as `model.retry`; a crash still restarts once. A rubric item whose `must_not_include` contains `REVIEW-FINAL`, `REVIEW-START`, `<...>`, `__FILL`, `{{` or `}}` is dropped as a whole with `review.warn`. The five Chinese executables keep their names; `featheragent-en`, `featheragent-tui-en`, `featheragent-webui-en`, `feather-plugin-en` and `feather-storage-en` are packaged beside them in every Release asset.

`v1.2.1-rc.3.5` fixes the M1/M3 findings from the rc.3.4 real-hardware retest. The guide no longer treats a placeholder example as task content: `GUIDE_SYSTEM` uses `__FILL_*__` tokens, a rubric item that only discusses placeholders/examples is dropped with `review.warn` while real items survive, and `must_include` accepts an array such as `["SYN","ACK"]` and requires every phrase (M1). Subjective criteria such as “concise and clear” are marked advisory and excluded from hardcheck and judge, and a rubric with no executable criterion at all is rejected after retries instead of being accepted because it is non-empty (M3). The S3 t6 prompt now explicitly requires one `tool.fs.read` call before answering (M4). rc.3.4 already made criteria task-specific, stopped feedback from echoing the literal phrase, and recorded every guide/judge rollout under `data/review-artifacts/<session>/`.

`v1.2.1-rc.3.2` fixed the three findings from the rc.3.1 real-hardware retest without touching the architecture: `min_points` became a soft item handed to the judge (with a broader Chinese-aware point count and a `review.warn`), review feedback used `〔1〕` labels instead of the bare `c1:` prefixes the exec model copied into answers, and `bench --json` carried a `metrics.env` fingerprint so numbers can be compared across runs.

`v1.2.1-rc.3.1` keeps the rc.3 architecture and fixes what the real-hardware retest found: the guide now gets a literal JSON schema plus a few-shot, its validation error is reinjected into retries instead of resending the same prompt, and a rubric with only descriptions is retried once and then evaluated judge-only with a `review.warn` event rather than degrading the whole round. Plugin settings gained `options_source`, so model fields show a real dropdown fed by the local model service while still accepting a typed name; the TUI plugin page saves on Enter from any field; permission prompts now show the full command/arguments on both front ends; and the product display is **FeatherAgent** (binaries and paths unchanged).

`v1.2.1-rc.3` made plugin settings a declaration: a plugin states its settings schema in `plugins/<name>/plugin.json` (`manifest.settings`: root, title, description, and `bool|int|number|string|enum` fields with range/options), the kernel relays it through the `plugin.settings` RPC and validates writes in `config.set`, and the TUI and WebUI render any plugin's form generically. It also closed the review-gate and S3 findings H1–H4 from the rc.2.1 retest: phrase-only rubrics with four criterion kinds and a pre-judge hardcheck, judge evidence that must be a verbatim ≥10-character window of the answer, an explicit “unknown tool + available tools” correction, and S3 t5/t6 prompts that ask for a single tool call.

Linux automation has **233 tests: 232 passed, 1 ignored by default** (90 lib, 38 plugin ×2, 5 kernel, 6 TUI, 4 WebUI ×2, 2 golden, 46 integration); the English worker/WebUI aliases repeat the plugin and WebUI modules, so those cases run twice. The ignored network-dependent test needs public network. `fmt`, `clippy -D warnings` and `scripts/ci.sh` pass on the committed tree. Release bench (rc.4.11, three runs): kernel **2,587,600 B (2.47 MiB)**; warm P50 **1.236 / 1.252 / 1.242 ms**; cold spawn P50 **5.428 / 5.483 / 5.428 ms**; RSS **1,792 / 1,920 / 1,792 KiB**; write P95 **5.899 / 5.999 / 7.642 µs**; all eight boolean gates are green, `diagnostics.platform` is `linux`, `write_gate_status` is `advisory` with `write_gate_raw:true` under `reliability:"medium"`, and `boot_gate_status` is `advisory`. Settings pages were verified at rc.3 on both front ends: TUI through a PTY and the WebUI bridge over WebSocket.

Windows x64 has gone through real-hardware rounds from v1.1.3 to v1.1.9, then rc.4.1 through rc.4.11. The rc.4.6 retest confirmed N32–N35 and exposed N36–N39; the rc.4.7 retest confirmed N37's gain (FA 21.5/25 and 41.6/56, 126 s/446 s with `tool.shell` allowed) and N38's recovery, could not measure N36 because leaked turns kept returning `interrupted`, and exposed N40 (formula-notation scoring), N41 (coarse partial credit) and N42 (stale turns after force-kill). The rc.4.8 candidate widens the formula rules, splits ML10 into four steps, and isolates runs by id; its real-hardware retest was 5/5 clean and exposed N43–N45. The rc.4.9 candidate retries empty evidence as an invalid vote, keeps the body before a malformed XML tail, and adds the verify-or-trust derivation rule. The rc.4.A candidate registers `tool.fs.list`, intercepts empty-name calls, and adds read-before-answer guidance; its Windows retest passed S1–S3 and exposed N51 (`.` path ambiguity), fixed in rc.4.B with an explicit `root:"workspace"` field. The rc.4.B Windows retest then passed all five checks plus N42 5/5 and small-a, and exposed only N53 (gate-status wording), documented in rc.4.C. The rc.4.C quick check then passed version/serve ready, N53, N51/N48/N50 and N42 5/5, and exposed N54 (missing-file errors still contained the host absolute path), fixed in rc.4.D. The rc.4.D retest closed N54 on both branches and N53's status label, and exposed N55 (a path escape plus a denied shell could end with an empty answer), fixed in rc.4.E together with the traversal escape N57 and the N56 documentation note. The rc.4.E retest then confirmed both on hardware (3/3 blocked turns answered; zero files written outside the workspace) and exposed only N57b, a checklist that expected the conditional `blocked_fallback` every time, corrected in rc.4.F. The rc.4.F retest then put N55 at 4/5 and exposed N58 (malformed calls bypassing the blocked-turn fallback), fixed in rc.4.10H; its 82-sample retest confirmed the fallback on hardware and left 1/82 unclassified, which rc.4.11 hardened with N59 (the third failure may change wording). The rc.4.11 retest passed both mock fixtures and 8/8 real samples, with 4 `tool.error` recoveries and one Ollama stall correctly attributed to the backend (N60). The 1.2.1-IV official line ships this code. Its Windows package contains ten exes (five Chinese, five English `-en`) and is cross-compiled; automation runs only on Linux. Wine 6.0.3 passed `version`, `doctor`, three `bench --json` runs, `serve` + `chat`, and N58/N59 fixture scenarios with a temporary stub; boot/RSS/write-gate under Wine are not Windows conclusions.
