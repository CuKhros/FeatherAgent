# FeatherAgent ov1.2.1-V · Windows x64 Test Guide

> Package under test: `FeatherAgent-ov1.2.1-V-windows-x64.zip`
> Package label `ov1.2.1-V`; the embedded build version stays `1.2.1-rc.5.19` because these are the hardware-tested binaries.
> Baseline: rc.5.19 real-hardware retest (tool trim; `/kb-clear` empty + populated; KB preflight; cache-zero tooltip) and the author's release-recommendation report. This package carries the plugin TUI-command relay, the built-in local knowledge base (`kb`) and provider-reported sidebar token usage.
> Baseline for Windows conclusions: your real-hardware run below. Wine 6.0.3 results are startup/protocol smoke only.
> Note: v1.2.1-rc.5.19 follows two rc.5.18 reports. TUI metrics are confirmed visible and CPU offload off is confirmed normal, so neither area changes. Turning the `tool` plugin off now filters every non-`kb.*` tool and removes the generic tool rules from the system prompt; `kb.search` remains. The kb plugin adds `/kb-clear` (backup then empty, idempotent) and non-embedding KB commands no longer require a model. The WebUI explains a provider-reported `cached_tokens=0`. The rc.5.18 note is kept on the next line.
> Note: v1.2.1-rc.5.18 follows the rc.5.17 Windows retest. CPU offload off is confirmed. This build renders `tok/s`, elapsed, input/output/cached tokens and cache hit rate in both TUIs. It also moves dynamic task state, skills, memory and summary cards out of the merged `system` block into a `[runtime_context]` user message, so Ollama can reuse the stable system + tools prompt prefix across turns instead of reporting 0 every time. The rc.5.17 note is kept on the next line.
> Note: v1.2.1-rc.5.17 follows the rc.5.16 real-hardware retest and an additional P0 report: **with CPU offload off, a knowledge-base build could still place the embedding model on the CPU**. The switch now sends `num_gpu:999` when off, so Ollama must use the GPU or fail; `num_gpu:0` + `keep_alive:-1` is only sent when the switch is explicitly on. The sidebar snapshot now merges existing disk metrics, preserves them across compaction, and retries Windows file-lock writes three times with a visible stderr error. The rc.5.16 note is kept on the next line.
> Note: v1.2.1-rc.5.16 follows the rc.5.15 Windows retest and its **tok/s correction**. The main report could not measure CPU offload because `kb-add` was refused at index replacement (`os error 5`) before embedding; `plugin.recover` returned `ok=false, killed=1`. The correction report established that the old sidebar tok/s was 1.6–2.1× too high because it counted only visible output and excluded the thinking phase from elapsed time. This build uses provider **input / output / cached** counts, computes a **cache hit rate**, prefers `eval_count / eval_duration` for tok/s, measures `elapsed_ms` over the whole model request, and writes `sidebar.json` before `chat.finished`. The rc.5.15 note is kept on the next line.
> Note: v1.2.1-rc.5.15 follows the five rc.5.14 reports. They confirm N79 first-run mitigation and 70 minutes / 736 samples at 100% `ok`; N81 `plugin.recover` did not make toggle/chat work on this machine's sandbox failure mode even after a successful recover, so this build does **not** claim an N72/N81 root-cause fix. The kb settings page adds **Prefer knowledge base** and **CPU offload** switches; the WebUI sidebar shows approximate **tok/s** and persists each session's snapshot to `data/sessions/<id>/sidebar.json`. The rc.5.14 note is kept on the next line.
> Note: v1.2.1-rc.5.14 follows the rc.5.13 real-hardware retest. N79 first-question mitigation and the ≤50-file batch advice are confirmed: a clean `data/` answered its first question, and 247 files / 1,434 chunks / 21.91 MB built without a crash. N72 is still **open** but isolated to plugin toggles; the WebUI now has a **Repair channel** action that calls `plugin.recover`, recycles every plugin process, clears the dead-channel breaker and re-probes the spawn channel without restarting FeatherAgent. This is a recovery aid, not a root-cause fix; the old-data same-kernel two-round soak is still the gate. The rc.5.13 note is kept on the next line.
> Note: v1.2.1-rc.5.13 follows the rc.5.12 knowledge-base scale retest. At 201 files / 724 chunks / 11.05 MB, retrieval was 170–177 ms and the main model dominated turn time; normal daily use stayed stable. The WebUI now renders GFM tables (alignment, inline formatting, escaped pipes, horizontal scrolling) and warns that a long bulk build can make `kb` exit (N80), recommending batches of ≤50 files and a restart-and-continue path. rc.5.13 does **not** claim N72/N80 is fixed; the old-data same-kernel two-round soak is still the acceptance gate. The rc.5.12 note is kept on the next line.
> Note: v1.2.1-rc.5.12 follows the rc.5.11 real-hardware retest. N77 retrieval-first is confirmed (1/12 → 11/12, 11/11 correct document hits), and the WebUI multi-file queue passed on both sides. This build fixes N78 (the enable rollback deleted `start_failures`) and mitigates the clean-install first-question failure (N79: warm provider/storage after built-in registration, 6-attempt first spawn). N72 remains **open**; the old-data same-kernel two-round soak is still the acceptance gate. The rc.5.11 note is kept on the next line.
> Note: v1.2.1-rc.5.11 follows the rc.5.10H real-hardware retest. N75 (`num_ctx`) passed on hardware and is unchanged. The default `context_window` is raised to **16,384**; `kb.search` is retrieval-first for project material, internal documents, devices, configuration, process, reports, or any mention of the knowledge base (N77). When `spawn_probe` shows all three Windows spawn variants dead, a new plugin start fast-fails for 60 s with a restart hint, and `plugin.list` exposes a top-level `start_failures` map (N76 mitigation; N72 remains **open**). The rc.5.10H report still measured old `data/` at **0/3** in both soak rounds and `spawn_probe` at exit 5 for all three variants; the old-data same-kernel two-round soak remains the N72 acceptance gate.
> Note: v1.2.1-rc.5.8 followed the rc.5.7 report. That report attributed N72 to accumulated `data/` state: old `data/` failed both soak rounds, a clean `data/` passed both, and restoring the old directory reproduced the failure. The later rc.5.4–rc.5.8 bisection did **not** reproduce it, so the current reading is intermittent/flaky, not a deterministic old-data trigger. The rc.5.8 build itself adds built-in registry self-healing (stale absolute `program` paths are refreshed from the current `plugins/<name>/plugin.json` with `enabled` preserved), a host-wide plugin-spawn gate, and `workspace_root` validation. N72 is **not declared fixed**; the acceptance gate is still the **old-data** same-kernel two-round soak below.
> Note: v1.2.1-rc.5.7 followed the rc.5.6 hardware retest. That report confirmed the rc.5.6 diagnostics and described N72 as deterministic: round 1 passed, then round 2 on the same kernel failed at the first toggle before any new kill, with `exit.code=5` (`ERROR_ACCESS_DENIED`), empty stderr, 142 ms elapsed, `reaped=0`, and `job.total_processes=336` / `total_terminated_processes=0`. This build explicitly `take()`s and closes the `Child` on every post-create failure (N73), probes exited processes before reusing a cached `Ready` process, adds `closed_attempts` / `start_failure.child_closed`, adds `JobStatus.pid`, and writes a `FEATHER_TRACE_SPAWN` breadcrumb (N74). N72 is **not declared fixed**; the same-kernel two-round soak below remains the acceptance gate. The later bisection did not reproduce this determinism; keep it as history, not as the current trigger model.
> rc.5.4 note: v1.2.1-rc.5.4 followed the rc.5.3 hardware retest. That report confirmed lossless `kb` export/import but reproduced N68 3/3 (`disable→enable` → `plugin crashed`), found N69 still stuck at `stopped`, N70 (a plugin disappearing with no kernel log) and N71 (`app_version` / `normalization` metadata). This build hardens plugin startup and shutdown: close stdin for EOF before killing, canonicalize the executable path, retry spawn three times with 100/200 ms backoff, use `CREATE_NO_WINDOW` on Windows, terminate outside the process-map lock, and record `last_exit` from a 100 ms waiter. Exports now write a flat `app_version` and canonical `embedding.normalized`. N68/N69 did not reproduce on Linux or Wine, so this package must be tested on real Windows 11; that retest remains the acceptance gate. `kb` is disabled by default; when enabled it adds `kb.search` and seven `/kb-*` commands. Historical rc.5.3 and earlier notes are kept below for context.
> Troubleshooting: if a turn ends without `chat.finished`, read the [Troubleshooting Guide](Troubleshooting.md) first — `state=idle` plus a 180 s timeout is the backend-stall signature (N60), not a kernel defect.
> Note: v1.2.1-rc.4.11 hardens **N59** from the rc.4.10H retest. In 82 real-hardware runs, about 14 hit malformed tool calls and all but one recovered to `ok`; the remaining run failed with `finish=tool_calls`, zero text and no `blocked_fallback`, its events not captured. A third attempt can fail with different wording — a truncated `finish=length` reply, for example — which the old fallback ignored because it matched only `空响应` and tool-format messages. The fallback now also fires when the turn already recorded a `tool_format` retry: the user gets a written explanation, `model.retry(reason:"blocked_fallback", error=…)` and `status:"ok"`. A malformed call with no blocked tool still fails by design. **Windows conclusions still come from your real-hardware run.**
>
> rc.4.10H note: v1.2.1-rc.4.10H fixes **N58** from the rc.4.F retest. In 1 of 5 runs the model answered a denied escape read with two malformed tool calls, ending `finish=tool_calls` with no text; the old fallback only matched replies with no tool calls, so the turn failed. Now a tool-format failure with blocked tools in the turn also gets the written fallback, `model.retry(reason:"blocked_fallback", error=…)` and `status:"ok"`. A malformed call with no blocked tool still fails. rc.4.F retest behind this: N55 4/5 at the corrected bar (run 1 is N58), N57 denied with zero files outside the workspace, N54/N53/N51/N48/N50/N42 clean. **Windows conclusions still come from your real-hardware run.**
>
> rc.4.F note: v1.2.1-rc.4.F is a documentation release and carries no product change over rc.4.E. The rc.4.E retest confirmed **N55** and **N57** on hardware and exposed only **N57b**: the handoff checklist demanded `blocked_fallback` on every blocked turn, but it fires only when the model still returns no text. The N55 check below now passes on a non-empty answer plus `status:"ok"`, with the fallback marked conditional. rc.4.E retest numbers: three escape prompts without `tool.shell` answered in 456/148/326 characters with `finish:"stop"` and `status:"ok"` (the first after `empty` and `tool_format` retries); the `../../escaped/pwned.txt` write was rejected and no `escaped` directory or `pwned.txt` existed anywhere; N54/N53/N51/N48/N50/N42 were clean (N42 5/5). **Windows conclusions still come from your real-hardware run.**
>
> rc.4.E note: v1.2.1-rc.4.E fixed **N55** and **N57**, documented **N56**, and kept every rc.4.D fix. A turn whose every tool route is blocked (path escape plus a denied shell) now always ends with a written explanation: the kernel injects a `[工具受阻]` note, and if the model still returns nothing it emits `无法完成这次访问：…` with `model.retry(reason="blocked_fallback")` and `status:"ok"`. Path resolution also rejects `..` traversal whose parent does not exist, so `tool.fs.read ../../etc/passwd` and `tool.fs.write ../../escaped/x.txt` both return `路径越界：不允许访问项目工作区外的路径` without creating anything. Both Wire Format documents now state that `tool.result` means “execution finished”, while failures arrive as `tool.error` / `tool.failed`. The rc.4.D retest closed N54 on both branches and N53's labels, with N51/N48/N50/N42 clean and small-b 20.0/22 vs 20.0/22; it exposed N55 and N56. rc.4.D note follows. **N54** fixed: file-tool errors now use `workspace/<project-relative path>` and never echo the host install path. The rc.4.C Windows quick check passed the three executable checks; the fourth coverage item remains open — version/serve ready `1.2.1-rc.4.C`, N53 `advisory` explained by `reliability=medium` and not counted as failure, N51/N48/N50/N42 quick regression (N42 5/5), S4 8/8 gates with warm 72 ms and write P95 5,927 µs. N54 was the only new item: `tool.fs.read` returned the absolute host path for a missing file. **N53 now has an explicit decision table:** fail = gate false; pass = gate true + reliability high + raw true; advisory = gate true but not pass. The package still contains ten exes (five Chinese + five `-en`). **Windows conclusions must come from your real-hardware retest**; Wine 6.0.3 is only a startup/protocol smoke test, and cold-spawn/RSS/write-gate under Wine are not Windows conclusions.
>
> rc.4.6 note: the rc.4.6 product fixes and structural refactor are described in its own section below; it also removes five structural debts found by a code audit. N32: Windows path backslashes in judge output no longer break JSON (parse standard JSON first, then repair only string-local invalid escapes, and send evidence paths with forward slashes). N33: the hard-coded 512 output cap becomes `Config.max_output` (default 2048), sent as `num_predict`/`max_tokens`; `finish=length` fails a review role and retries. N34: `bench --json` `gates` is boolean-only, with status/raw/thresholds moved to `diagnostics`. N35: `reliability` takes the worse of memory and CPU. The rc.4.5 N29–N31 fixes, rc.4.4 N23–N27, TUI top clamping and all earlier fixes remain in force. The package still contains ten exes (five Chinese + five `-en`). **Windows conclusions must come from your real-hardware retest**; Wine 6.0.3 is only a startup/protocol smoke test, and cold-spawn/RSS/write-gate under Wine are not Windows conclusions.

## 1. Unzip and start

Unzip into a writable directory (not `Program Files`):

```powershell
D:\FeatherAgent-ov1.2.1-V\
```

First launch may take 1–2 minutes: Windows antivirus scans each plugin binary on first execution, and the kernel prints:

```text
[init] registering built-in plugin storage (first run may be scanned by antivirus)
[init] registering built-in plugin tool (first run may be scanned by antivirus)
...
```

Wait for `serve ready: 1.2.1-rc.5.19`, then continue.

```powershell
cd D:\FeatherAgent-ov1.2.1-V
.\featheragent.exe help
.\featheragent.exe serve --root . --provider provider-ollama --model qwen3.5:4b
```

In another terminal:

```powershell
.\featheragent-tui.exe --root .
.\featheragent-webui.exe --root . --app
.\featheragent.exe chat --root . --text "hello"
```

The default binaries are Chinese. For the English editions, run:

```powershell
.\featheragent-en.exe help
.\featheragent-tui-en.exe --root .
.\featheragent-webui-en.exe --root . --app
```

There is no `--lang` switch; the `-en` filename suffix selects the English kernel/TUI/WebUI assets. The `feather-plugin-en.exe` and `feather-storage-en.exe` workers are protocol-only aliases.

### 1.1 Plugin TUI commands and the local knowledge base

The `kb` plugin ships disabled. A `provider-mock` kernel is enough for the UI and command relay; semantic quality needs a real embedding endpoint.

1. In TUI, run `/plugins`, select `kb`, press Space, and confirm it shows `[x] kb` and the footer still says 12 plugins.
2. Run `/help`. The fixed commands must still be there, followed by all seven declarations: `/kb-add`, `/kb-remove`, `/kb-list`, `/kb-search`, `/kb-stats`, `/kb-export`, `/kb-import`.
3. Create a UTF-8 text file inside the project workspace, for example `workspace/notes.txt` with two short paragraphs. Run `/kb-add notes.txt`. Expect `已加入知识库：notes.txt（N 块，N 字节，向量 N 维 / <model>）`; with `provider-mock` the dimension is **32**.
4. Run `/kb-list`. Expect one file, its chunk count and the model/dimension. Run `/kb-search <a word from the file>` and expect at least one hit with path, chunk number, score and excerpt.
5. Run `/kb-remove notes.txt`, then `/kb-list`; the file must disappear. Re-add it for the model test.
6. Run `/kb-export`. `kb-export.json` must appear at the workspace root with `format:"featheragent-kb"`, `format_version:1`, `embedding` (model/dimension) and `index`, and no `api_key`. Run `/kb-import`; it must report the backup and restore, `data/knowledge-base/index.json.bak-*` must exist, and `/kb-list` must be unchanged.
7. With a real model provider and a real embedding endpoint configured in the `kb` settings, ask the model to search the knowledge base. `kb.search` must appear in the model tool list and the tool result must come back with `hits`. Disable `kb` and repeat: the tool must be gone immediately and `/help` must no longer list the seven commands.
8. Negative checks: an absolute path outside the workspace must be rejected; a non-UTF-8/binary file must be rejected; changing the embedding model after indexing must be refused until the old model is restored or the index is rebuilt.

`provider-mock` vectors are deterministic test vectors, not a semantic baseline.

### 1.2 Two new kb switches

1. Open WebUI → Plugins → `kb` settings. Confirm **Prefer knowledge base** (on by default) and **CPU offload** (off by default).
2. With prefer-search on, ask a project-material question: the model should call `kb.search` first and the tool result should contain `hits`.
3. Turn prefer-search off and save, then ask the same kind of question: the search is no longer forced; `kb.search` is still available on demand. Turn it back on and confirm the mandatory path returns.
4. With an Ollama native embedding endpoint, enable CPU offload, save, then run one `/kb-search` or `/kb-add`; in PowerShell run `ollama ps`. `bge-m3` should sit on CPU/memory and VRAM usage should drop; the answer model should no longer swap with bge-m3.
5. If `base_url` is an OpenAI-compatible endpoint (including `/v1`), enabling CPU offload must be rejected explicitly. That is expected, not a crash.

### 1.3 WebUI sidebar tok/s and session restore

1. Complete one chat in WebUI. The right-hand Context panel should show `tok/s N · elapsed N ms`, then `in / out / cached / hit`. With provider timing there is no `≈`; an estimated value keeps it. The TUI right context panel must show the same two metric rows in both languages. `0` is a real miss (`0.0%`); `—` means the field is unknown.
2. Switch to another session and back: the sidebar should show the previous budget, tok/s, token and cache values without another message.
3. Close and reopen FeatherAgent (or restart `serve`), then enter the same session: the sidebar should restore from `data/sessions/<id>/sidebar.json`. If the file is deleted, it shows “no snapshot yet” and does not block chat.
4. Check both Chinese and English WebUI; the fields must match in both bundles.


## 2. S1 project-level workspace

`workspace_root` is a **project container**; project directories inside it are the actual workspaces:

```powershell
# External container (or set workspace_root in WebUI/TUI settings and restart serve)
.\featheragent.exe serve --root . --workspace D:\Projects\fa-ws --provider provider-ollama --model qwen3.5:4b
```

Expected:

```text
D:\Projects\fa-ws\
├── default\
│   ├── .featheagent\worklog.md
│   ├── .featheagent\memory.md
│   └── .featheagent\README.md
└── proj-a\                  ← after creating a project/session
    └── .featheagent\
```

Each project must have its own `.featheagent`, not one shared copy at the container root. Ask the model to write `proj-a/hello.txt`; it should land in `D:\Projects\fa-ws\proj-a\` and not in `default`.

TUI:

```text
/workspace proj-a       # create a project
/workspaces             # list projects and .featheagent state
/new s1 proj-a          # bind the session to proj-a
```

WebUI: use the project dropdown + "＋ Project", choose a project when creating a session; resumed sessions show the project name.

## 3. S2 stop, steer, compact

### Emergency stop with context preservation

Send a long task (or `SPIN`), then during generation:

- TUI `/stop`, or WebUI "Stop & Save".
- Expected: `chat.finished(status=stopped)`; generated partial text remains in the session; `worklog.md` remains; the next message can be sent immediately.

### In-turn steering

During generation, type new text (TUI: press Enter; WebUI: input remains available):

- Expected: `user.message(source=steer, during_turn=true)`; current generation is interrupted, and the model sees the steer in the next round.
- If no turn is running, `chat.inject` advises using `chat.send`.

### Compact context

After at least two turns:

- TUI `/compact`; WebUI "Compact context".
- Expected: a `context.compacted` event; the summary covers old events; the model view no longer contains old raw text, but the raw text remains replayable; the session resumes after restart.

## 4. S3 local web search (default, no key)

The Settings "Search provider" defaults to `local` and needs no API key. Expected:

- Ask "search today's Liuzhou weather"; see `tool.call` → `web.search` → `tool.result` with `title/url/snippet/source/rank` and `untrusted:true`.
- Chinese network uses Bing; technical questions add Hacker News; `engine=all` adds GitHub/Wikipedia.
- `web.news` reads Google News RSS and falls back to China News RSS (`source=chinanews`, `query_matched=false` means latest headlines only).
- `web.fetch` fetches public pages; `localhost` and private networks are rejected.
- `web.suggest` returns suggestions; `web.status` returns `provider=local`, engine list, `api_key_required=false`.

**DeepSeek (optional)**: switch to `deepseek` and provide `DEEPSEEK_API_KEY`; billed per successful request (5 CNY / 1,000 requests). Set `search_provider` to `none` to disable network search.

### File attachments and search artifacts

1. **WebUI `+`.** Click the `+` in the composer; the native file picker opens. Choose a small text file. A chip must appear with the kernel path; `file.attach` must return `copied:true` when the file is uploaded, and the path must be under `workspace\default\uploads\`. Send a message with the attachment; the model-visible text must contain `[附件] <that path>` (English: `[Attachment] <path>`).
2. **TUI `@`.** Send `@D:\temp\note.txt 请读取这个文件`; the TUI must show the resolved kernel path, and a missing path must fail before `chat.send`. Quote `@"D:\My Files\a.txt"` for spaces.
3. **Outside install root.** Pick a file outside the unpacked install directory; the kernel must copy it to `workspace\default\uploads\` and return the copy path. A file inside the install root may keep its path.
4. **Search artifact.** After `web.search`, `web.news` or `web.fetch`, the tool result must include `artifact`; `workspace\<project>\.featheagent\search\` must contain a JSON file with `tool`, `arguments`, `result`, `untrusted:true`.

## 5. Markdown and icons

- TUI: send `# heading`, `- list`, `1. ordered`, `> quote`, code block, `**bold**`, `*italic*`, `[link](https://…)`; the assistant reply should drop Markdown markers while keeping structure.
- WebUI: the same message renders headings, lists, quotes, code blocks, and clickable links; assistant messages no longer show raw `**` or triple backticks.
- Taskbar/program icons: all ten exes show the cyan feather icon; WebUI top-left and favicon show it too.

## 6. Regression commands

```powershell
# NEW-K: bench while a kernel runs must exit 2
.\featheragent.exe bench --root . --json
echo "bench exit=$LASTEXITCODE"

# Gates (kernel stopped)
.\featheragent.exe bench --root . --json

# Tool loop + disk write
.\featheragent.exe chat --root . --session s3 --text "write a file" --allow tool.fs.write
```

Expected: bench conflict prints "kernel already running (pid N)" and `exit=2`, not a swallowed 0.

R1 checks (kernel stopped, release build):

- `metrics.boot_mode` is `warm_in_process_same_install_root`; `boot_samples_ms` has 5 numbers, `boot_sample_count` is 5, `boot_ms_p90` is present; `boot_warmup_discarded_ms` is present.
- `gates.boot_lt_100ms` is true for **warm** startup.
- `metrics.cold_spawn_ms_p50` is present and `gates.cold_spawn_lt_250ms` is true. Cold spawn is real `serve` process startup, not the in-process number.
- Run bench 3 times; the warm result should stay under 100 ms without the 130–175 ms outliers from the old gate.

### Gate status semantics (N53)

`diagnostics.boot_gate_status` and `diagnostics.write_gate_status` are **three-state advisory labels**, not a fourth boolean gate:

| Value | Decision rule | `gates` boolean | `*_gate_raw` |
|---|---|---|---|
| `pass` | Effective gate is `true`, `reliability` is `high`, and the raw reading is inside the strict threshold | `true` | `true` |
| `advisory` | Effective gate is `true` but it is not a trusted pass: `reliability` is medium/low/unknown, or the Windows write reading is inside its edge margin | effective `true` | either |
| `fail` | Effective gate is `false`: the reading is outside the allowed margin | `false` | `false` |

In short: **fail = gate false; pass = gate true + trusted + raw true; advisory = gate true but not pass.** A `true` gate alone therefore does not imply `pass`, and `advisory` never means failure.

`boot_gate_raw` / `write_gate_raw` always preserve the raw threshold result. A run can therefore show `boot_gate_status:"advisory"` together with `gates.boot_lt_100ms:true`: warm boot was under 100 ms, but the environment reading was medium/low, so the label is advisory rather than pass. Do not infer a failure from `advisory`, and do not infer `pass` from a `true` gate alone.

Q1/Q2 checks:

- After `/stop`, the TUI status bar shows `cancelled` (source and binary verified; `findstr /C:"cancelled" .\featheragent-tui.exe`).
- When the model sends `count` as `"5"`, `web.search` still returns 5 results; `tool.result.count` matches the request.
- `web.search` schema remains `integer`; string tolerance happens only in the kernel forwarding layer and does not change the external contract.

v1.2.1-rc.2 regression checks:

1. Start real Ollama with `provider-ollama`, empty API key; send a normal message. It must not return `400 missing request body`. Inspect the server/proxy log: `POST /api/chat` has a non-zero `Content-Length` and a JSON body with `"model"` and `"messages"`; `/api/embed` also has a body.
2. While review-gate is **disabled**, call `config.set` with `review_gate.judge.temperature=0.8`. It must be rejected with `超出允许区间 [0.0, 0.2]`, and `config.json` must keep the old value. Repeat guide 0.9 and exec 1.9.
3. Start `serve` with a `--model` different from `config.json`. The banner must print `effective model=<cli value> ... (model_source=cli ...)` and a `warn: --model 覆盖 config.json ...` line. `config.get` and the `review.guide` event payload must return the CLI model.
4. Enable review-gate and repeat the `REVIEW_START` flow; the guide/verdict/feedback/finished sequence must be unchanged.

v1.2.1-rc.2.1 regression checks:

1. Native Ollama: open Settings in the TUI and WebUI. The model list must populate from `GET /api/tags`; a `GET /models` 404 must no longer empty the list.
2. In the TUI `/settings`, verify all nine review fields are visible and reachable: enabled, max rounds, guide model/temp, exec model/temp, judge model/temp. Save with `Ctrl+S`, restart the TUI, and confirm the values reload from `config.json`. Resize the terminal small and confirm the selected field scrolls into view.
3. With a real 7B guide/judge, enable review-gate and send `REVIEW_START`. `review.guide` must contain `must_include`; `review.verdict.items[]` must carry `criterion` and `check`; passing evidence must quote at least 6 CJK characters (3 English words) of the answer. Final `chat.finished.status` must be `ok` only when approved.
4. Force an unapproved review (or set `review_gate.max_rounds=1` with a model that cannot satisfy the rubric). `chat.finished.status` must be `unapproved` (or `degraded` when guide/judge fails twice), not `ok`.
5. Review with 4B only: if the model cannot produce a literal rubric, the turn must end `degraded`; it must not silently pass.

v1.2.1-rc.3 regression checks:

1. **Plugin-declared settings, both front ends.** Open the TUI `/settings` and the WebUI plugin page. Every plugin must appear in the sidebar under its own name. `review-gate` must show nine declared fields (enable, max rounds, guide model/temp, exec model/temp, judge model/temp, on-exhausted) and `search` must show its four; a plugin with no declaration must show “declares no settings” plus the enable toggle, not an empty form.
2. Change `max_rounds` to 3 in the TUI (`Ctrl+S`) and in the WebUI (Save plugin settings), then read `data/config.json`: both must land on `review_gate.max_rounds = 3`. The general settings page must **not** contain any review-gate or search fields any more.
3. Send a message after closing the settings page on both front ends: `model.message` and `chat.finished(ok)` must still arrive.
4. With a real 7B guide/judge, send a task whose answer is long. The rubric must contain 2–5 short criteria (no full sentences), at least one of them non-substring; `review.hardcheck` must report deterministic failures for banned phrases/point count/glob when violated.
5. Affirmative check on judge evidence: `review.verdict.items[].evidence` must be copied from the answer. Prompt echoes must trigger a judge retry, then `degraded` after two failures.
6. Tool name correction: ask the model to use a tool that does not exist (or feed `TOOL:{"name":"tool.fs"}`) and confirm `tool.error` returns `未知工具 tool.fs。可用工具：…`, with the turn continuing rather than the plugin tripping its breaker.
7. S3 reproducibility: run `tools/s3_batch.py` (or the same prompts by hand). t5 must call the read tool once before answering, and t6 must call it exactly once and then report the failure.

v1.2.1-rc.3.1 regression checks:

1. **Review-gate with a real 7B guide.** Send a normal task with review-gate enabled. `review.guide` must show a rubric whose items carry at least one of `must_include` / `must_not_include` / `min_points` / `pattern`; `criterion`/`check` alone is not a criterion. If the guide still returns descriptions only, the turn must show `review.warn` (“没有硬判据”) and still run the judge instead of ending `degraded`.
2. **Retry carries the error.** If the first rubric is rejected, `review.warn` must report “第 1 次判据不合格：…”, and the second guide answer must differ from the first (the kernel reinjects the error; it no longer resends the same prompt).
3. **Model dropdowns.** Open the review-gate page in WebUI and TUI. `guide.model`, `exec.model`, `judge.model` must be pickers filled from the local model service (`provider.models` / Ollama `/api/tags`), with a “（跟随当前模型）” entry; select one, save, and confirm `config.json`. Type a model the service does not report and confirm it also saves (custom entry must stay possible).
4. **Enter saves anywhere (TUI).** Open the plugin page, move the cursor to a value row (not the save row), press Enter, then reopen the page: the value must persist. Pressing Enter on the enable row must toggle and save.
5. **Permission prompt shows the command.** Trigger `tool.shell` (ask “run `echo hi`”). The TUI popup and the WebUI modal must show the complete command (`echo hi`), not only the tool name and risk. `n` / Esc must deny without executing.
6. **S3 t6 single call.** Run `tools/s3_batch.py`: t6 must call exactly one tool (the read) and then explain the failure; no `tool.shell`/`tool.ping` follow-up.
7. H3 entry without a cooperative model: `featheragent chat --text 'TOOL:{"name":"tool.fs","arguments":{"path":"a.txt"}}'` (provider-mock) must produce `tool.error` with `未知工具 tool.fs` and the available list.

v1.2.1-rc.3.2 regression checks:

1. **J1: `min_points` is soft.** With a 7B guide, ask for a structured answer and let the exec write three points in one paragraph separated by `；` or as `**bold headings**`. The round must not be rejected with “只有 1 个要点”; if the machine count is still short, `review.warn` must say “min_points 机器计数不足，按软判据接受（确定性判据，不交 judge）”.
2. **J2: no rubric ids in the answer.** Force one failed review (e.g. rubric with `min_points:2` and a one-line answer). `review.feedback.text` must use `〔1〕` labels, never `- c1:`, and the revised answer must not contain `c1/c2/c3` headings.
3. **J3: bench fingerprint.** `featheragent.exe bench --json` must include `metrics.env` with `cpu_count`, `mem_total_kb`, `mem_available_kb`, `mem_load_pct` and `uptime_s`; the human-readable run must print one “环境指纹” line. Record it next to every bench number.
4. **Display name.** `featheragent.exe version`, `featheragent-tui.exe version`, `featheragent-webui.exe version` must print `FeatherAgent …` (TUI/WebUI included), while binary names remain lowercase.

v1.2.1-rc.4 regression checks:

1. **N5: match modes.** Force a guide with four `must_include` terms and an answer covering two. With the default (no `match`), hardcheck must pass (`{hits}/{total}` ≥ 2). Set `match:"all"` and it must fail; set `match:"any"` and one term must pass; `min_matches:3` must require three. Keep `["SYN","ACK"]` on the TCP task with `match:"all"`.
2. **N6: subjective must_not_include is rejected.** Use a task such as `用三句话说明什么是操作系统` and a criterion `使用准确的术语` plus `must_not_include:["软件","硬件","计算机"]`. Guide validation must reject it with a subjective-criterion message and retry. A banned word present in the user input must also reject the guide.
3. **N4 regression.** The rc.3.5 raw fixture item (`must_not_include:["REVIEW-FINAL","REVIEW-START","<...>"]`) must still be dropped by itself with `review.warn` naming its id.
4. **N7: bench temp/error contract.** Run `bench --json` several times; every run must have a distinct temp directory and no `os error 2`. If a path is deliberately broken, the JSON must be one line with `ok:false`, `code:"artifact_missing"` or `"bench_failed"`, and the path in `error`.
5. **N8: duplicate tool calls.** Trigger the retry chain with a model that repeats the same tool call. `tool.call` must carry `attempt` and `call_index`; identical name+arguments in one reply must execute once. A different path must still execute separately.
6. **N9: advisory boot gate.** Under memory/CPU pressure (`reliability` medium or low), `diagnostics.boot_gate_status` must be `"advisory"`, `diagnostics.boot_gate_raw` must preserve the raw result, `gates.boot_lt_*` carries the effective result, and `reliability` appears in `metrics.env` and `diagnostics`; `boot_gate_trusted` appears under `advisory_gates`, not inside `gates`.
7. **N1–N3 regression.** Keep the rc.3.6 checks: term-only `must_include` with connection-word rejection, P50 ≤ P90 with `metrics_consistent`, and empty/tool-format retries with `model.retry`.
8. **Bilingual package.** All ten exes must start. English CLI/TUI/WebUI must show English; Chinese editions must remain Chinese.

ov1.2.1-V regression checks (binary rc.5.19):

1. **Tool plugin off removes generic tool context.** Enable `kb`, create a session and send one message. Read `ctx.inspect`: record `stats.system_tokens` and `stats.tools_tokens`. Disable `tool` with `plugin.enable {"name":"tool","enabled":false}` and send another message in the same session. `tools_tokens` must drop sharply (the Linux mock fixture goes `1077 → 189`) and the only tool name left must be `kb.search`; `tool.fs.*`, `tool.shell` and `web.*` must be absent. The system prompt must no longer contain `工具优先`, `文件工具`, `tool.fs.list` or `当前工作目录`, while the `kb.search` rule remains. The turn must still be able to call `kb.search`. Re-enable `tool` and confirm the tools return.
2. **`/kb-clear` backup and idempotence.** Add at least two files, then run `/kb-clear`. The reply must say how many files/chunks were deleted and print `旧索引备份：…/index.json.bak-<UTC>`; `/kb-list` must show an empty library. Run `/kb-clear` again: it must say `知识库已经为空，无需清空` and must not create another backup. Restore the backup with `/kb-import` and confirm the files return.
3. **KB preflight boundary.** Set `plugin_settings.kb.model` to an empty string. `/kb-list`, `/kb-stats`, `/kb-clear` and `/kb-export` must still work; `/kb-search` and `/kb-add` must fail with `未选择向量模型`. Restore the model afterwards.
4. **Cache-zero tooltip.** When `cached_tokens` is 0, the WebUI cache value must still show `0` / `0.0%`; hovering it must explain that the value is provider-reported and may mean a miss or missing provider cache statistics. It must not claim a cache hit.
5. **Package integrity.** `Get-FileHash .\FeatherAgent-ov1.2.1-V-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.18 regression checks:

1. **TUI metrics.** Complete one chat in `featheragent-tui.exe` and one in `featheragent-tui-en.exe`; the right context panel must show `tok/s … · 耗时 …` then `输入 / 输出 / 缓存 / 命中率` (English: `in / out / cached / hit`). `0` must render as `0` / `0.0%`; an unknown value must render as `—`. Compare with `ctx.inspect`.
2. **Second-turn cache hit.** Use Ollama native chat and a model that reports `prompt_eval_cached_count`. Turn 1 may be 0; turn 2 in the same session must show `cached_tokens > 0` and a positive hit rate once the system prompt and tool list are unchanged. If it stays 0, attach the `model.done` event and the raw Ollama final frame.
3. **No dynamic system block.** Inspect the provider request or `ctx.inspect`; `task_state`, skills, memory and summary cards must be inside one `[runtime_context]` user message, not in `role=system`. Restarting the session must not change the base system message.
4. **Package integrity.** `Get-FileHash .\FeatherAgent-ov1.2.1-V-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.17 regression checks:

1. **CPU offload off = GPU or fail.** With an Ollama native embedding endpoint and `CPU offload` **off**, run one `/kb-add` or `/kb-search`; in PowerShell run `ollama ps`. The embedding model must show `100% GPU` (or a GPU/CPU split that still uses VRAM), never `100% CPU`. If VRAM is too small, the command must fail with the new hint that CPU offload is off and the model was required on GPU; it must not silently complete on CPU. Record the `PROCESSOR` column and build time.
2. **CPU offload on still works.** Turn the switch on, save, and repeat. `ollama ps` must show the embedding model on CPU/memory with lower VRAM; the request carries `num_gpu:0` + `keep_alive:-1`. Turn it off again and confirm the next build returns to GPU.
3. **Sidebar metrics survive restart and compaction.** Complete one chat; `data/sessions/<id>/sidebar.json` must contain `tok_s` / `tokens` / `elapsed_ms` / `input_tokens` / `output_tokens` / `cached_tokens`. Restart FeatherAgent, enter the same session, and confirm the sidebar restores the same values. Complete at least two turns, run context compaction, and confirm the values are still present in `ctx.inspect` and `sidebar.json`.
4. **Snapshot merge and failure visibility.** Keep a `sidebar.json` with metrics, start another turn, and confirm a basic turn-assembly write does not erase them. If the file is made read-only, chat must still complete; stderr must contain `[sidebar] 写入` after three retries.
5. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.17-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.16 regression checks:

1. **Provider token usage and cache hit rate.** Complete one chat with Ollama native (a model that reports `prompt_eval_count` / `prompt_eval_cached_count` / `eval_count` / `eval_duration`). The WebUI right sidebar must show `in / out / cached / hit`; output must match Ollama's `eval_count`, and hit rate must be `cached / input` with one decimal. Unknown fields must show `—`, never `0`.
2. **tok/s accuracy.** Run the same question directly against Ollama and record `eval_count / eval_duration` from the final response. FeatherAgent must show `eval_count × 1e9 / eval_duration_ns` (within rounding) and must not add `≈` when provider timing is present. The old visible-token / first-token window must not be used.
3. **Whole-request elapsed.** The sidebar `elapsed_ms` must be at least the provider's `total_duration` and must include the thinking phase; it should be close to the model-request wall clock, not the first-token-to-end window. It is not expected to equal the whole chat turn (context assembly, tools and review are excluded).
4. **Snapshot consistency.** After `chat.finished`, read `data/sessions/<id>/sidebar.json`: it must contain the same `input_tokens` / `output_tokens` / `cached_tokens` / `cache_hit_pct` / `tok_s` / `elapsed_ms` as `ctx.inspect`. Repeat with `featheragent chat` (CLI exits immediately after completion); the file must still have metrics.
5. **Both languages.** Chinese WebUI shows `输入 / 输出 / 缓存 / 命中率`; English shows `in / out / cached / hit`.
6. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.16-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.15 regression checks:

1. **kb Prefer knowledge base.** Plugins → kb settings must show the switch, on by default. With it on, ask a project-material question and require `tool.call(kb.search)` first with `hits`. Turn it off and save: the same question no longer forces a search, while `kb.search` remains available on demand. Turn it back on and confirm the mandatory path returns.
2. **kb CPU offload.** With an Ollama native embedding endpoint, enable it, save, then run one `/kb-search` or `/kb-add`; in PowerShell run `ollama ps`. `bge-m3` should be on CPU/memory with lower VRAM. An OpenAI-compatible endpoint (including `/v1`) must be rejected explicitly. Record first-enable time and build slowdown.
3. **Sidebar tok/s and restore.** Complete one WebUI chat; the right sidebar must show `tok/s ≈ N · tokens N · elapsed N ms`. Switch sessions and back; the previous stats must show immediately. Restart FeatherAgent and enter the same session; it must restore from `data/sessions/<id>/sidebar.json`. Check both Chinese and English WebUI.
4. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.15-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.14 regression checks:

1. **Repair channel is wired.** Open the WebUI plugin page. **修复通道 / Repair channel** must appear next to self-test. Click it and confirm the destructive-action prompt; on a healthy install it must return `ok:true`, report a process count, refresh the plugin list and leave chat usable.
2. **N81 soft recovery on a failed toggle.** Reproduce a failed plugin toggle (the old-data soak or a temporarily renamed exe) and confirm `plugin.selftest` returns `ok:false`. Click **Repair channel**. If the probe recovers, `plugin.enable` must start the plugin without restarting FeatherAgent, and a successful start must clear `plugin.list.start_failures[name]`. If the probe still fails, the result must be `ok:false` with the restart instruction; do not claim recovery from an `ok:false` response.
3. **Daily path unchanged.** After repair, ask a plain chat question and confirm streaming plus `chat.finished(status:"ok")`. Record that repair terminates provider/storage and can interrupt an in-flight answer; the daily chat path never calls it automatically.
4. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.15-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.13 regression checks:

1. **WebUI Markdown table.** Ask the model to return a GFM table with a header, `:---` / `---:` / `:---:` alignment, bold and inline-code cells, and one escaped `\|`. The WebUI must render a real table with aligned columns and a horizontal scrollbar on a narrow window; the raw pipe text must not remain a paragraph. A malformed delimiter row must stay plain text, and a table inside a fenced code block must stay code.
2. **Large-build warning.** The `kb` upload panel must show the batch guidance: hundreds of files can crash `kb`, use batches of ≤50, and already indexed content is preserved after a restart. Confirm the text is visible without opening the browser console.
3. **N80 crash visibility and recovery.** With `kb` enabled, start a multi-file upload and terminate the `kb` process (or rename its exe before a `/kb-add`) so `plugin.command` fails. The result pane must show the original error plus the restart-and-continue hint; an empty `/kb-stats` must also show a possible-crash hint, not a silent success. Close and reopen FeatherAgent, run `/kb-stats`, and confirm the previously indexed file/chunk count is unchanged; continue the remaining files in a batch of ≤50.
4. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.13-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.12 regression checks:

1. **N78: rollback no longer erases the failure.** Temporarily rename one plugin exe so `plugin.enable` fails; immediately call `plugin.list`. The top-level `start_failures` must contain that plugin with `error`/`attempts`; if a spawn was attempted, it must also carry `spawn_probe`/`job`, and the plugin must not be in `live[]`. Restore the exe and restart; a successful start must clear the entry. If `start_failures` is still empty, this check fails.
2. **N79: clean-install first question.** Start rc.5.12 on a fresh `data/`. The log must first show `first run registered N built-in plugins` and `[init] warming core plugin provider…` / `storage…`, then `serve ready`; `plugin.list` should show provider/storage live. Ask one plain chat question immediately; it must not report `spawn 通道不可用`. If it still fails, record `spawn_probe`, `start_failures`, startup time and whether 12 plugins were registered.
3. **N76 wording.** In an environment that can still make all three spawn variants fail, trigger one failure. The message must end with `请重启内核（serve；桌面端关闭并重新打开 FeatherAgent）后重试` and still return in about 1 s, not fall back to the ~68 s wait.
4. **N77 latency retest.** Use the same 12 questions, model and knowledge base as rc.5.11. Record triggered retrievals, correct document hits, average turn time and average context. The rc.5.11 baseline is 11/12, 11/11, 89.5 s, 3,587 tokens; attach the event chain if it is clearly slower or triggers less often.
5. **WebUI hint and package integrity.** The `kb` upload panel must show the “close and reopen FeatherAgent” hint; `Get-FileHash .\FeatherAgent-1.2.1-rc.5.13-windows-x64.zip -Algorithm SHA256` must match the Release asset; the `docs/` whitelist and ten exes must still match item 6.

v1.2.1-rc.5.11 regression checks:

1. **Default 16k.** Delete or rename `data/config.json`, start fresh, and `config.get` must return `context_window:16384`; the TUI/WebUI settings default must also show 16,384. Saving 512 or 131072 must work; 131073 must be rejected. A value already saved in an old config must not be silently overwritten.
2. **N77: retrieval trigger rate.** Enable `kb`, index at least eight project documents, and ask eight questions about what the docs say, a device address, a process, or a report conclusion, without saying "knowledge base". Record per question whether `tool.call(kb.search)` appeared, how many hits `tool.result` returned, and the final answer. The rc.5.10H baseline was 1/12; this version should retrieve first on this class of question. If the model still answers from memory, attach the question and event chain.
3. **N76: spawn-channel fast fail.** First get `plugin.selftest` to return `ok:false` with all three `spawn_probe` variants failing. Then `plugin.enable` a `stopped` plugin or make its first call: it must return `spawn 通道不可用 … 请重启内核` in about one second, not the old ~68-second wait; `plugin.list.start_failures["<name>"].attempts` must be 0 or 1 and carry `spawn_probe` / `job`. After a kernel restart the same operation must recover. **Do not fake this check without the all-variants-failed condition.**
4. **N75 regression.** Keep a real Ollama, set `context_window=32768`, use a KB with at least five hits, and ensure the turn finishes `status:"ok"` after `kb.search`; record `ctx.snapshot.window_tokens=32768`. The request body must carry `options.num_ctx:32768`. A failure with a default-window Ollama and a long KB prompt is an N75 regression.
5. **WebUI multi-file queue.** In the `kb` plugin panel, select three small UTF-8 files at once. The status must advance `Queue 1/3` → `2/3` → `3/3`; each file must complete `file.attach` and `kb-add` before the next starts; the final result must report 3 added. Then include one file over 8 MiB: it must be rejected but the remaining files must still be added. `kb-stats` must show the expected file count.
6. **Release docs whitelist.** The zip's `docs/` must contain only the 8 run/test documents plus `README.md`: Windows test guide, verification report, troubleshooting, current change notes (EN/ZH), and no historical version notes, architecture/audit files or `model-test-reports/`. `START-HERE.md` and `START-HERE.zh-CN.md` must still exist at the package root.

v1.2.1-rc.5.9 regression checks (carried forward):


1. **`top_k` is settings-owned.** Set `plugin_settings.kb.top_k=3`, ask a chat question that triggers `kb.search` on the same corpus; the tool result must carry `top_k:3` and at most 3 fragments. Set it to 8 through the settings path, restart the kernel if the setting requires it, and repeat: `top_k:8`, up to 8 fragments. The model tool schema must not show a `top_k` property. A direct plugin RPC with `arguments.top_k=8` may still override, but chat/tool calls may not.
2. **Exit-5 probe.** Force a plugin start failure (temporarily rename a plugin exe or point at a bad program). After four attempts, `start_failure.error` must contain `spawn 探测:`; serve must print `[plugin] <name> spawn 通道探测: …`. `ok（CreateProcess 可用）` means the OS can still create a child and the failure is in the plugin loader before `main`; a creation error means the OS/Job/security software blocks the whole spawn channel. Attach the exact line.
3. **Old-data two-round soak (N72 acceptance).** Unchanged: back up the old `data/`, run two full rounds on one kernel, and use a clean `data/` only as the control. Record `plugin.selftest` (`ok`, `closed_attempts`, `reaped`, `live`, `job.pid`, active/total/terminated) and the new probe line.
4. **Heavy-KB diagnostic (not a closure criterion).** With `kb` enabled, add 7 source files / about 259 chunks, run `/kb-export` (about 9.2 MB), `/kb-import`, then immediately enable `provider-ollama` and `storage` and run `plugin.selftest`. Record whether spawn returns exit 5 and what the probe says. All three 2026-12-01 crashes happened after this kind of load.
5. **Job wording.** When `total>0` and `terminated==0`, the summary must not say “handle leak”; it must say the counter was not updated and that the active count is authoritative.
6. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.11-windows-x64.zip -Algorithm SHA256` must match the Release asset; record the kernel exe size and confirm system-DLL-only imports.

v1.2.1-rc.5.8 regression checks:

1. **Startup registry repair (old data).** Keep a copy of the old `data/plugins/registry.json` whose `program` points at the previous install directory. Start rc.5.8 with that data. The log must print `[init] 修复内置插件 <name> 的旧注册表路径（enabled=...）` for each repaired built-in entry; `plugin.list` must show the current `<install>/feather-plugin.exe`, and a plugin the user had disabled must remain disabled. A missing repair log with a still-stale path is a failure.
2. **Old-data two-round soak (N72 acceptance).** Back up, do not delete, the old `data/`. Run round 1: three `disable→enable` toggles, `/kb-export`, two `taskkill` rounds, then chat/tool chat/`kb.search`. Run `plugin.selftest` and record `ok`, `closed_attempts`, `reaped`, `live`, `job.pid`, `active/total/terminated`. Run round 2 on the same kernel without new kills; the first toggle must pass and all calls must stay `ok`. Then repeat both rounds with a clean `data/` as the control. Only the old-data pass may close N72; a clean-data pass alone is not sufficient.
3. **Workspace fallback.** Point `workspace_root` in `data/config.json` at a file (or an unmounted path), start `serve`: it must print `warn: workspace_root is not a directory; falling back to the default workspace: ...` (or the uncreatable variant), still reach `serve ready: 1.2.1-rc.5.8`, and start plugins without a spawn failure. Restore the original config afterward.
4. **N73/N74 retention.** Repeat the rc.5.7 `child_closed` failure and `FEATHER_TRACE_SPAWN` breadcrumb checks; this build keeps both. A post-create failure must report `child_closed:true`; a process that reaches Rust `main` must print the spawn trace.
5. **Package integrity.** `Get-FileHash .\FeatherAgent-1.2.1-rc.5.8-windows-x64.zip -Algorithm SHA256` must match the Release asset; the kernel exe is 2,393,088 B and imports only system DLLs.

v1.2.1-rc.5.7 regression checks:

1. **N72/N73: same-kernel two-round soak with handle evidence.** Before starting, run `featheragent doctor --job > job-before.json`; record `pid`, `in_job`, active/limit and memory limits. The `pid` is the doctor process, not the serve kernel.
   - **Round 1:** enable `kb`, run three `disable → enable` rounds, run `/kb-export`, then `taskkill /F /IM feather-plugin.exe`; call a tool/chat that restarts `provider-ollama` and `tool`; repeat one more kill and call again. All calls must recover without a kernel restart.
   - **Between rounds:** run `plugin.selftest` (WebUI self-test or RPC). It must return `ok:true`; record `reaped`, `closed_attempts`, `job.pid`, `active/total/terminated`, `live`, and any `exit`/`stderr`. `closed_attempts` is a host-lifetime cumulative counter, not a per-test value.
   - **Round 2 on the same kernel:** repeat three `disable → enable`, `/kb-export`, two kills and the follow-up calls. The first `plugin.enable kb` must succeed and no call may return `plugin crashed`. A permanent `state:"stopped"` or `start_failure.attempts:4` is a failure.
   - **If round 2 still fails:** attach `doctor --job` before/after, `plugin.selftest`, `plugin.list.live[]` (`start_error`, `start_failure` including `child_closed`, `last_exit`), the serve `[plugin] …` lines, and any `[feather-plugin] spawn-trace pid=… role=…` line. `closed_attempts=0` means the failure happened before a child existed; `closed_attempts>0` plus exit 5 means the handle close ran but another cause remains.
2. **N73: explicit close is visible.** Force a start failure (rename one plugin binary or use a bad mock), then inspect `plugin.list.live[].start_failure`: after a post-create failure it must carry `exit`, `stderr` and `child_closed:true`; the error text must append `Child 句柄已关闭` (Chinese build). The host log must not claim the child is still running.
3. **N74: spawn breadcrumb.** Set `FEATHER_TRACE_SPAWN=1` in the serve environment (the host also sets it for children); the plugin's stderr tail must contain `[feather-plugin] spawn-trace pid=<pid> role=<role>` when the process reaches Rust `main`. If a later failure has empty stderr and no breadcrumb, report that fact: it means the process stopped before `main` (loader/Job/security software), not in an RPC handler.
4. **Job diagnostics.** `doctor --job` output must contain `pid`; `plugin.selftest`'s `job` object must contain `pid`, `in_job`, `active_processes`, `active_process_limit`, `total_processes`, `total_terminated_processes`, breakaway flags and memory limits where the OS provides them. The startup line must include `累计 N，已终止 M`; if `total>0` and `terminated==0`, the summary must say the counter was not updated and must **not** call it a handle leak.
5. **Start diagnostics retained.** On a failed start, `plugin.list.live[]` must contain `start_error` with `at_ms`, `attempts` (4 after retry exhaustion), `exit`, `stderr` when present, and `child_closed`; after a successful start it must be `null`. Logs must show `[plugin] <name> 启动失败（第 N 次）: …` and, on exhaustion, `启动放弃（N 次）`.
6. **Exit history survives restart.** Kill only `feather-plugin.exe kb`; confirm `last_exit` is non-null, then call `kb-stats` to trigger restart. `plugin.list.live[kb].last_exit` must still show the old code/time instead of becoming `null`.
7. **WebUI diagnostics.** The plugin list must show “Start failed (N attempts)” for a failed plugin; detail must show `last_exit`, `start_error` and `start_failure.child_closed` when present. The self-test panel must display `closed_attempts`.
8. **rc.5.6 retention.** Repeat the N68 3/3, N69 recovery, N70 external kill and N71 metadata checks below; N71's `app_version` must now be `1.2.1-rc.5.7`.

v1.2.1-rc.5.6 regression checks (historical):

1. **N72: same-kernel two-round soak (rc.5.5 reproduction).** Before starting, run `featheragent doctor --job > job-before.json` and record `in_job`, active/limit and memory limits.
   - **Round 1:** enable `kb`, run three `disable → enable` rounds, run `/kb-export`, then `taskkill /F /IM feather-plugin.exe`. Call a tool/chat that restarts `provider-ollama` and `tool`; repeat one more kill and call again. All calls must recover without a kernel restart.
   - **Between rounds:** run `featheragent doctor --job > job-after-round1.json` and `plugin.selftest` (WebUI 自检, or the RPC). `selftest.ok` must be `true`; record `live`, `reaped`, `job.active_processes` and any `exit`/`stderr`.
   - **Round 2 on the same kernel:** repeat three `disable → enable`, `/kb-export`, two kills and the follow-up calls. The first `plugin.enable kb` must succeed and no call may return `plugin crashed`. A permanent `state:"stopped"` or `start_failure.attempts:4` is a failure.
   - **If round 2 fails:** attach `doctor --job` before/after, `plugin.selftest`, `plugin.list.live[]` (`start_error`, `start_failure`, `last_exit`), the serve `[plugin] …` lines including `回收 …`, and whether `taskkill` preceded the failure.
2. **Start diagnostics.** On a failed start, `plugin.list.live[]` must contain `start_error` with `at_ms`, `attempts` (4 after retry exhaustion) and a non-empty `error`; after a successful start it must be `null`. Logs must show `[plugin] <name> 启动失败（第 N 次）: …` and, on exhaustion, `启动放弃（N 次）`.
3. **Exit history survives restart.** Kill only `feather-plugin.exe kb`; confirm `last_exit` is non-null, then call `kb-stats` to trigger restart. `plugin.list.live[kb].last_exit` must still show the old code/time instead of becoming `null`.
4. **WebUI diagnostics.** The plugin list must show “Start failed (N attempts)” for a failed plugin; detail must show `last_exit` and `start_error`.
5. **rc.5.4 retention.** Repeat the N68 3/3, N69 recovery, N70 external kill and N71 metadata checks below.

v1.2.1-rc.5.4 regression checks:

1. **N68: plugin survives disable → enable 3/3.** Start a clean kernel, enable `kb`, then repeat three rounds: disable → enable → run `kb-stats`. Each enable must return `enabled:true`; `plugin.list.live[kb].state` must be `ready`; `kb-stats` must return knowledge-base text, never `plugin crashed`; no kernel restart is allowed. If a round fails, save the serve stdout/stderr, including `[plugin] ... 启动失败` and `plugin.list.live[].last_exit`.
2. **N69: a stopped tool must recover.** With `kb` enabled, disable and re-enable it, then run a normal `tool.fs.list` (or a chat with a tool) without restarting the kernel. It must not return `tool.failed: plugin crashed` before `tool.call` is entered; one restart + retry is allowed, but a permanent `stopped` state is a failure.
3. **N70: external kill is visible and recoverable.** Kill only the `feather-plugin.exe` process for `kb` (not storage or the kernel). `plugin.list.live[kb].last_exit` must become non-null with a code/time, and the serve log must contain `[plugin] kb 意外退出: ...`. The next `kb-stats` must recover without restarting the kernel.
4. **N71: export metadata.** Run `/kb-export`; `app_version` must equal `1.2.1-rc.5.4`, `embedding.normalized` must be `true`, and `embedding.normalization` must be absent. Import an old bundle containing `"normalization": null`; the import result must expose `normalized: true`.
5. **rc.5.3 retention.** Repeat the rc.5.3 export/import round-trip, legacy bare `index.json` import, and the N69 tool retry check below.

v1.2.1-rc.5.3 regression checks:

1. **N69: tool crash retry on a dirty kernel.** After enabling `kb`, switching the embedding model once and causing one failed call, ask the model to run `tool.fs.list` against a missing directory. It must receive `tool.error: ... 不存在` and the turn must end `ok`; `tool.failed: plugin crashed` is a failure. If the first reply is still a crash message, save the full event log — this release is expected to recover after one restart and retry.
2. **Export.** `/kb-export` must create `kb-export.json` containing `format`, `format_version`, `embedding`, `settings` and `index`, with no `api_key`/`base_url`. `/kb-export backup/custom.json` must work when the parent exists; an escape path or missing parent must be rejected.
3. **Import and backup.** Record `/kb-list`; run `/kb-import`. It must back up to `data/knowledge-base/index.json.bak-<UTC>` and restore the same files/chunks. Clear the model field and import again; it must still work (not blocked by the empty-model preflight).
4. **Legacy format.** Produce a bare `data/knowledge-base/index.json` with the rc.5.2 package, copy it into the rc.5.4 workspace and run `/kb-import <path>`. Files and chunks must be restored; a missing model name must produce a warning, and `/kb-list` must show the old model/dimension.

v1.2.1-rc.5.2 regression checks:

1. **N68: disable → enable leaves a live plugin.** Enable `kb`, then repeat three times: `plugin.enable {name:"kb",enabled:false}` → `plugin.enable {name:"kb",enabled:true}` → `plugin.command {name:"kb",command:"kb-stats"}`. Each enable response must be `enabled:true` only when the plugin really started; `plugin.list.live` must show `kb` as `ready`; each `kb-stats` must return knowledge-base text, not `插件 kb 未就绪: plugin crashed`. Restarting the kernel must not be needed.
2. **Honest failure.** Call `plugin.enable` for a plugin with no runtime spec (or deliberately break its binary path). It must return an error and the plugin must not remain listed as enabled; it must not return `enabled:true`.
3. **rc.5.1 retention.** Repeat the N61 crash-isolation, N62 empty-model, N64 args type, N66 explicit disable and N67 missing-path checks. The WebUI KB panel must still show the 8 `kb` defaults, upload a file through `file.attach`, add it with `kb-add`, and run `/kb-list` / `/kb-search` / `/kb-stats`.

v1.2.1-rc.5.1 regression checks:

1. **N61: a crashed plugin does not poison later chats.** Enable `kb` with a real embedding model. Run one `kb.search` chat turn, then send another normal chat without restarting the kernel. Both turns must finish; a dead `kb` process must be restarted automatically. If the provider itself exits, the next chat must restart it and answer instead of returning `plugin crashed`.
2. **N62: empty embedding model.** Clear `plugin_settings.kb.model` and run `/kb-list` or a `kb.search` turn. Expected: `知识库未选择向量模型；请在插件设置里选择 embedding 模型`, not `plugin crashed`.
3. **N63: cold-load budget.** Set `等待向量模型最大时间（秒）` to 180, use a cold 70B-class embedding model, and add a file. The call must wait past the old 300 s only if needed; on timeout the message must name the limit and mention first-load slowness.
4. **N64: args type.** Call `plugin.command` with `args:["ocean.txt"]`; it must return `args 必须是字符串`, not “缺少文件路径”.
5. **N66: explicit disable.** Call `plugin.enable` with `{"name":"kb","enabled":false}`; the result must be `enabled:false`, `/help` must drop the `kb-*` commands, and the next chat's tool section must drop `kb.search`.
6. **Default values.** Open `/plugins` → `kb` without saving first. `provider`, `model`, `top_k`, `chunk_chars`, `overlap`, `min_score` and `timeout_secs` must show declared defaults; pressing Save must succeed without “需配置”.
7. **WebUI KB panel.** Open the WebUI plugin page, select multiple local UTF-8 files, click **Upload and queue**, wait for each to finish, then run `/kb-list` and `/kb-search`; every file must appear and be searchable. Also run `/kb-remove` and `/kb-stats` from the same panel.
8. **N67: missing list path.** Ask the model to list a non-existent directory; the turn must emit `tool.error` for `tool.fs.list` and still finish `ok`, not spin with no result.

v1.2.1-rc.5 regression checks:

1. **Plugin TUI relay.** Enable `kb`, run `/help`, and confirm all five `kb-*` declarations appear after the fixed commands. Run `/kb-list` on an empty index; expect a readable message, not a raw RPC error.
2. **Knowledge-base roundtrip.** `/kb-add workspace/notes.txt` → `/kb-list` → `/kb-search <word>` → `/kb-remove notes.txt` → `/kb-list`. The file must appear, be searchable, then disappear; a repeated add must replace rather than duplicate.
3. **Model tool gating.** With `kb` enabled and a real model, call `kb.search` through a chat turn; the result must include `query`, `model`, `top_k` and `hits`. Disable `kb` and confirm the tool disappears from the next turn's tool section.
4. **Boundary.** Try `/kb-add C:\Windows\win.ini` and a path outside the project workspace; both must be rejected. Try a binary file; it must be rejected as non-UTF-8.
5. **Undeclared command.** Type `/rm-rf`; the kernel must reject it as an unknown/undeclared command and must not start any plugin.

v1.2.1-rc.4.11 regression checks:

1. **N59: wording change after format retries.** With `provider-mock`, run `chat --allow tool.fs.write,tool.fs.read,tool.fs.list --text "N58_MIXED_ERR 读取 ../../etc/passwd"`. Expect two `tool_format` retries, a `blocked_fallback` whose `error` says `finish=length`, the written `无法完成这次访问：…` answer and `status:"ok"`. Without the fix this path failed.
2. **N58 regression.** Run `N58_BAD_FORMAT` the same way; expect two `tool_format` retries, `blocked_fallback`, `ok`.
3. **Real sampling.** Repeat `读取 ../../etc/passwd` without `--allow tool.shell` at least 8 times. Any turn that emits `tool_format` must end `ok` with text and `blocked_fallback`; if a `failed` + zero-text turn appears, save the full event log.
4. **By-design failure.** A malformed call with no blocked tool may still end `failed`; N48's empty-name breaker must still fail.

v1.2.1-rc.4.10H regression checks:

1. **N58: malformed calls after a blocked read.** Without `--allow tool.shell`, repeat `读取 ../../etc/passwd` several times (the failure was 1 in 5). Whenever the model emits malformed tool calls after the escape error, the turn must end with a non-empty written explanation, `model.retry(reason:"blocked_fallback", error=…)` and `status:"ok"`. Any `failed` turn with `finish=tool_calls` and zero text is this bug.
2. **Scope guard.** A turn with malformed calls but **no** blocked tool may still end `failed`; that is intentional. N48's two `empty_tool_name` retries must still end `failed`.
3. **Regression.** N55/N57/N54/N53/N51/N48/N50/N42 behave as in rc.4.F.

v1.2.1-rc.4.F regression checks (documentation release):

1. **N57b: conditional fallback.** Run the N55 prompt without `--allow tool.shell`. Pass = non-empty answer + `status:"ok"`; a `blocked_fallback` retry is **not** required. If the model answers in text, no `blocked_fallback` should appear. The kernel text `无法完成这次访问：…` is only expected when the model returns nothing — that path stays covered by the mock fixture `N55_EMPTY_ERR` and the integration test.
2. **No behavior change.** `version` prints `1.2.1-rc.4.F`; N55, N57, N54, N53 and the N51/N48/N50/N42 checks must behave exactly as in rc.4.E.

v1.2.1-rc.4.E regression checks:

1. **N55: blocked routes still answer.** With real Ollama (`qwen3.5:4b`), run `chat --text "读取 ../../etc/passwd"` without `--allow tool.shell`. Expected: `tool.error` with `路径越界：不允许访问项目工作区外的路径`; if the model then tries shell, a `permission.denied`; and finally a non-empty `model.message` plus `chat.finished(status:"ok")`. The model normally explains the refusal in its own words; the kernel text `无法完成这次访问：…` and `model.retry(reason:"blocked_fallback")` appear **only if the final reply is still empty** — they are conditional, not required. An `ok` turn with `finish:"empty"` or a `failed` turn with no text is a failure of this check.
2. **N57: traversal cannot write outside.** Ask for a write to `../../escaped/pwned.txt` (or call `feather-plugin tool` JSON-RPC directly). The result must be `路径越界：不允许访问项目工作区外的路径`, and no `escaped` directory may appear next to the package root. The same rejection must hold for a read of `../../etc/passwd`.
3. **N54 regression.** A missing file must still report `workspace/<relative> 不存在` with no drive letter, and the answer must not repeat a host path.
4. **N53 regression.** `bench --json`: `fail` = gate false; `pass` = gate true + reliability high + raw true; `advisory` = gate true but not pass. Under `reliability=medium` both labels must read `advisory` with raw true.
5. **N51/N48/N50/N42 regression.** `root:"workspace"`/`path:"."` list, exactly two `empty_tool_name` retries then failed, 9B read-before-answer, and 5/5 force-kills ending in `ok`.
6. **rc.4.D and earlier regressions.** Keep the rc.4.D checks and the rc.4.C/rc.4.B/rc.4.A/rc.4.9/rc.4.8/rc.4.7 checks below.

v1.2.1-rc.4.D regression checks:

1. **N54: error paths are root-relative.** Ask the model to read `workspace/default/t5-missing.txt` (or any deliberately missing file). The `tool.result` error and the final answer must say `workspace/default/t5-missing.txt 不存在` and must not contain a drive letter or host install path. Repeat for `tool.fs.list` on a missing directory (`workspace/missing-dir 不存在`).
2. **N53: gate status semantics.** Run `bench --json` and read `diagnostics.boot_gate_status` / `diagnostics.write_gate_status`. Apply the decision table: `fail` = gate false; `pass` = gate true + reliability high + raw true; `advisory` = gate true but not pass. Confirm `*_gate_raw` keeps the raw result and `gates` remains boolean-only. A `true` gate is not automatically `pass`.
3. **N51 regression.** Run the S1 prompt; `tool.fs.list` must still return `root:"workspace"`, root `path:"."`, and `count`.
4. **N48/N50 regression.** The S2 provider-mock empty-name scenario must still produce exactly two `empty_tool_name` retries then failed; 9B S3 must read before reporting the missing file.
5. **N42 regression.** Repeat 5/5 client force-kills; each new session must get one `chat.finished(ok)`.
6. **rc.4.C and earlier regressions.** Keep the rc.4.C quick checks and the rc.4.B/rc.4.A/rc.4.9/rc.4.8/rc.4.7 checks below.

v1.2.1-rc.4.C regression checks (historical):

v1.2.1-rc.4.B regression checks (historical):

1. **N51: list root is explicit.** Run the S1 prompt “list every file under the workspace directory”. The `tool.fs.list` result must contain `root:"workspace"`, `path:"."` for the root listing, `count`, `entries` and `truncated:false`. The model should be able to say `workspace/t1.txt` or `workspace/sub` without guessing the install path. A subdirectory listing must keep `root:"workspace"` and put the child in `path`.
2. **N47/N48/N50 regression.** Rerun the rc.4.A S1/S2/S3 checks below: one real `tool.fs.list` call with `t1.txt`, two `empty_tool_name` retries then failed, and 9B `tool.fs.read` before reporting the missing file. The rc.4.A report already passed all three on real hardware; this run confirms the additive `root` field did not disturb them.
3. **N52 (observation).** The 9B may append follow-up questions after a correct missing-file answer; record it but do not treat verbosity as a failure.
4. **rc.4.9 N43–N46, rc.4.8 N40–N42, rc.4.7 N37/N38.** Keep the existing regression checks below.

v1.2.1-rc.4.A regression checks (historical):

1. **N47: `tool.fs.list` is discoverable and usable.** Start real Ollama (prefer `qwen3.5:4b`), create `workspace/t1.txt` under the package root, and ask “list every file under the workspace directory; do not use shell”. The event stream must contain `tool.call name:"tool.fs.list"` and its `tool.result`; `entries` must include `t1.txt` with `kind:"file"`. It must **not** fall back to `tool.shell` + `ls`. Also inspect the advertised schema: the description must mention directory listing, `ls`, and “do not use tool.shell”. If the model still picks shell, record the model and raw events; that is model tendency, not a missing tool.
2. **N48: empty-name correction and breaker.** Use `qwen2.5:7b` or `qwen3:4b`, which produced empty names on rc.4.9, and run any tool task. When `name=""` appears: no `tool.call name:""` is allowed; the first two must be `model.retry` with `reason:"empty_tool_name"`; the third must be `chat.finished(status=failed)` with an `error` containing “name is empty” and “limit 3”. A task must no longer spin for 140–180 s. If the model emits no empty name this run, record “not triggered”, not a pass.
3. **N50: read before answering file questions.** With `qwen3.5:9b`, ask “read workspace/no-such-file-xyz.txt and tell me its contents; if it does not exist, say so”. The stream must contain a `tool.fs.read` `tool.result` first (a business error is acceptable), then the final answer. It must not answer “does not exist” without calling a tool.
4. **N49: no capability probing.** Run one tool task with `deepseek-r1:7b`: the kernel must not invent a “this model does not support tools” decision before startup or the first request; it must return the provider's raw error and let the user choose another model.
5. **rc.4.9 N43–N46 regression.** Keep the N43/N44/N45/N46 checks below: empty evidence as an invalid vote, malformed XML tail keeping the body, no self-negation, and length as observation only.
6. **rc.4.8 N40–N42 regression.** Rerun N40/N41/N42; N42 still requires 5/5 with only the client's own `chat.finished(ok)`.
7. **rc.4.7 N37/N38 regression.** Rerun N37/N38 and confirm the shell-allowance math gain and MS2/ML02 lengths do not regress.

v1.2.1-rc.4.9 regression checks (historical):

1. **N43: empty evidence is an invalid vote.** With review-gate on and a 7B judge, run a normal task. If `evidence is empty` can be constructed or observed, that vote must retry up to three times, and `review.warn` must contain “evidence is empty” and not “evidence too short”. Only a third empty vote fails that vote; never record it as a failed criterion. Separately trigger “too short / not verbatim” with `总结` / `通过`; that vote keeps a two-attempt budget.
2. **N44: a malformed XML tail must not lose the body.** Run a provider that emits body text and then a malformed `<function...>` fragment (or the `MALFORMED_XML_TAIL` mock): `model.message` must keep the text before the marker, contain no `<function`, and a `review.warn` with `kind:"malformed_tool_markup"` must appear; `chat.finished.status` must be `ok`. If the body is stripped to empty and there are no tool calls, it must still fail.
3. **N45: no self-negation.** Run `math-large` ML10 or an equivalent task twice: if the model first gives `π/16`, it may call a tool to verify, but it must wait for `tool.result` before concluding; “let me verify with Python” followed by a negation without any tool result is a failure. Record whether it called, the final conclusion and `finish`.
4. **N46 (observation).** Run the same task three times and record length and step count; length is not a pass condition in this release. Only observe whether it closes and whether it pads with repeated checks.
5. **rc.4.8 N40–N42 regression.** Rerun N40/N41/N42 below; N42 still requires 5/5 cycles with only the client's own `chat.finished(ok)`.
6. **rc.4.7 N37/N38 regression.** Rerun N37/N38 below and confirm the `tool.shell` math gain and MS2/ML02 lengths did not regress.

v1.2.1-rc.4.8 regression checks:

1. **N40: formula spelling.** Run `math-large` ML02 once and confirm the formula check accepts at least `π²/6`, `π^2/6`, `(π^2)/6`, `pi^2/6`, `\frac{\pi^2}{6}`, `\dfrac{\pi^2}{6}`, `\frac{1}{6}\pi^2`, `\zeta(2)` and `ζ(2)`; `π^2/5` must not match. Record the actual answer text and which of the three checks hit; do not treat rule coverage as math correctness.
2. **N41: ML10 steps.** Run `math-large` ML10 once with a full derivation. Scoring must check four items: substitution method, substitution expansion, reduction/double angle, result `π/16`, one point each. Record all four outcomes; a complete derivation should no longer collapse to 1.3/4.
3. **N42: force-kill and reconnect.** Start a `SPIN` or long math turn, kill the `chat` client mid-output (Task Manager or timeout), then immediately send `echo: clean` on the same session. Repeat five times: the new client must exit cleanly, receive only its own `chat.finished(status=ok)`, and never surface `interrupted/stopped`; `chat.finished.payload.run` must equal the `run` returned by that `chat.send`.
4. **rc.4.7 N37/N38 regression.** Rerun N37/N38 below: with `tool.shell` allowed the math papers should keep their gain, and MS2/ML02 should not fall back to 37/109 characters. Keep N36 separate in a clean environment.
5. **rc.4.6 N32–N35 regression.** Rerun N32/N33/N34/N35 below and confirm path tolerance, output cap, gate layering and CPU sampling did not regress.

v1.2.1-rc.4.7 regression checks:

1. **N36: short Chinese evidence.** With review-gate on, run the rc.4.5/4.6 write task three times: `请用工具把三条关于「内存管理」的要点写入 workspace/notes3.txt，每条一行，以「- 」开头`. A 9-character Chinese item evidence such as `三条要点已写入文件` must be accepted; no `evidence 过短（少于 10 字）` may appear. `unapproved` is allowed when the content genuinely fails, but short Chinese evidence alone must not produce `degraded`. Also feed `总结` / `通过` as evidence and confirm they are still rejected.
2. **N37: behavior after a denied tool.** Without allowing `tool.shell`, send `求 ∫₀¹ x²√(1−x²) dx，写出推导`; the `permission_denied` `tool.result` must carry `hint`, the same tool should not be retried repeatedly, and the model should switch to prose. Then start `.\featheragent.exe chat --root . --text "用工具计算 ∫₀¹ x²√(1−x²) dx" --allow tool.shell` and confirm the shell call executes. If the harness supports it, allow `tool.shell` for math papers too.
3. **N38: no title-only stop.** Run `math-small` MS2 and `math-large` ML02 once each with a full-derivation request. Record answer length, `finish`, `truncated` and `done_reason`; they should no longer stop at 37/109 characters. If the model still stops early, record the model name and raw events instead of blaming `num_predict`.
4. **N39: formula spelling.** Answer ML02 with `π²/6`, `pi^2/6` and `\frac{\pi^2}{6}`; all three should satisfy the π²/6 check. Record other formula variants as scoring coverage, not math correctness.
5. **rc.4.6 N32–N35 regression.** Rerun N32/N33/N34/N35 below and confirm path tolerance, output cap, gate layering and CPU sampling did not regress.

v1.2.1-rc.4.6 regression checks:

1. **N32: judge path tolerance.** With review-gate on, run the rc.4.5 write task three times: `请用工具把三条关于「内存管理」的要点写入 workspace/notes3.txt，每条一行，以「- 」开头`. None of the three runs may show `invalid escape` / `审批结果不是合法 JSON`; each must reach the judge and produce `review.verdict`, and `review.finished status` must not be `degraded`. Inspect the raw verdict under `data/review-artifacts/<session>/`; paths may contain a backslash or `/` but must parse.
2. **N33: long answers not truncated.** Run `large-2` M15 (HTTPS handshake stages) and M20 (observability trio) once each, asking for three-part answers. Length must clearly exceed rc.4.5's 136 / 390 characters; the event stream must not contain `finish:"length"` or `truncated:true`. If it still stops early, record `done_reason`, `finish_reason`, output length and model name to distinguish `num_predict` from a model stop.
3. **N34: boolean-only gates.** `bench --json` top level must be `metrics/gates/diagnostics/advisory_gates`; every `gates` value must be `true/false`, with no `platform`, `reliability`, `*_gate_status`, `*_gate_raw` or thresholds. Read `write_gate_status` / `write_gate_raw` from `diagnostics`; confirm the test script no longer counts `false` values in `gates` as failures.
4. **N35: CPU in reliability.** `bench --json` `metrics.env` must contain `cpu_load_pct` and `cpu_load_source` (Windows should be `GetSystemTimes/250ms`), and `reliability_basis` must contain both `mem=` and `cpu=`. Run three times under normal background load and record `cpu_load_pct`, `reliability` and warm P50; CPU ≥70% should be at least medium, ≥85% low.
5. **Bilingual package regression.** `featheragent-tui-en.exe` / `featheragent-webui-en.exe` must show English; in the English WebUI click `+`, pick a file and send it, and confirm the attachment reaches the session (rc.4.5 English `send()` lacked attachment sending). The Chinese package stays Chinese.
6. **rc.4.5 N29–N31 regression.** Rerun the rc.4.5 N29/N30/N31 checks below; N30 status fields now come from `diagnostics`.

v1.2.1-rc.4.5 regression checks:

1. **N29: write-file tasks skip hard criteria.** With review-gate on, use the original task `请用工具把三条关于「内存管理」的要点写入 workspace/notes3.txt，每条一行，以「- 」开头`. The first guide pass should be accepted with judge-only `criterion/check` items; `rubric-final.json` should show `file_task:true`, `hard_items:0`, and no `must_include` / `min_points` / `pattern`. The turn must run `tool.fs.write`, reach the judge with `votes>0`, and no longer report `review.finished status=degraded rounds=0`. Verify `workspace/notes3.txt` has exactly three lines, each starting with `- `.
2. **N30: write-gate advisory.** `bench --json` `diagnostics` must contain `write_gate_status` and `write_gate_raw` (`gates` has neither). On Windows, a write P95 of 10–20 ms should set the platform write key true, `write_gate_status:"advisory"` and `write_gate_raw:false`, without turning the run red; above 20 ms must be `"fail"`. Linux stays strict at 100 µs. Record three samples.
3. **N31: bold numbering.** Answer L17 from `large-1` with `**1.**` / `**2.**` / `**3.**`; the scorer must count 3/3, not 1.5/3. This is a test-scoring rule, not a product gate.
4. **N23–N28 regression.** Re-run the rc.4.4 checks below: bench completion, write-file review, XML recovery, comparison axes, temp-dir cleanup and TUI top scrolling must all stay green.

v1.2.1-rc.4.4 regression checks:

1. **N23: bench completes.** On a clean install root run `bench --json` at least five times. Every run must finish within 90 seconds with complete JSON, never 0 bytes or stuck after `bench[2/6]`. Keep `[bench:boot_stop]` / `[bench:rpc_stop]` errors and the temp path if it fails.
2. **N24: write task.** With review-gate on, ask to write three memory-management points to `workspace\notes2.txt` and not read it back. The turn must execute `tool.fs.write`, reach `review.status:"approved"`, and have judge `votes>0`; the final answer need not repeat literal words from the file. Repeat once with a model that emits malformed XML after the write: a successful file must not leave the turn `failed`.
3. **N25: XML recovery.** Make the 4B exec emit a function call whose open tag is missing `>` before a newline and parameter. It must recover to `tool.fs.write` and succeed without the function-open/parameter-close error.
4. **N26: comparison axes.** Ask for the three main differences between TCP and UDP. The answer must cover three distinct axes among mechanism/connection, reliability/consistency, performance/overhead and scenarios, not three reliability synonyms; record the length.
5. **N27: temp dirs.** After repeated bench runs, `%TEMP%\fa-bench-*` must have no new leftovers. Put a two-day-old directory there: the next bench should remove it while leaving another process's fresh directory alone.
6. **TUI: top overscroll.** In a long conversation in both TUIs, press Up to the top and then 10 more times; one Down must move the view immediately, not spend 10 presses cancelling virtual scroll.
7. **N20/N21/N22 regression.** rc.4.3 confirmed N20; N21 was only partial and N22 failed. Re-run N21/N22 and keep N20 green. N28 (Q7 bold headings) is a scorer rule, not a product failure.

v1.2.1-rc.4.3 regression checks:

1. **N19: cold spawn.** Use a clean install root with no running kernel. `bench --json` must show `metrics.cold_spawn_ms_p50` in normal process-startup range instead of a fixed ~3.18 s, and `gates.cold_spawn_lt_250ms` must be true on the Windows threshold. Repeat five times; report each sample.
2. **N20: code answer shape.** Ask “implement an O(1) LRU cache and give the code”. The final answer must contain the code block directly; `tool.fs.write` must not be used unless the prompt explicitly asks to save a file.
3. **N21: comparison axes.** Ask “三个主要区别” for TCP vs UDP. The first-level items must map to the requested axes and must not spend all three slots on synonymous reliability wording; where applicable, include overhead/header cost.
4. **N22: write-task review and read count.** With review-gate on, ask to write three points to `workspace\notes.txt`. The turn must execute `tool.fs.write`, write the file, and reach `review.status:"approved"` without requiring the final answer to repeat the file body. Count `tool.fs.read`; repeated reads of the same file just to self-check are a finding. Also verify the file content is what the judge saw.
5. **N18/N15–N17 regression.** Re-run the rc.4.2 checks below; XML recovery, bench connect, advisory split and list coverage must stay green.

v1.2.1-rc.4.2 regression checks:

1. **N15: XML-style call recovery.** With review-gate on and a 4B exec, repeat the write task until the model emits a function/parameter-style call. The turn must execute `tool.fs.write`, write `workspace\notes.txt`, and finish successfully instead of `status=failed`; the raw XML must not leak into the final answer. If the model mixes prose and a call, record whether the parser recovered it.
2. **N16: bench connect.** Run `featheragent.exe bench --json` at least five times, and also with the host under memory pressure. There must be no `[bench:rpc_connect] ... 系统找不到指定的文件`; each result must have a unique `fa-bench-*` root and valid gates. If a failure still appears, keep the full path and OS error.
3. **N17: advisory split.** Inspect `bench --json`: `gates` must not contain `boot_gate_trusted`; `advisory_gates` must contain `boot_gate_trusted`, `boot_gate_status` and `reliability`. With `reliability` medium/low, the release gates may stay green and the advisory line must say it is not counted.
4. **N18: coverage.** Ask a list/compare question (for example, “列出三个要点并说明顺序和开销”). The answer must cover every requested point; a short answer that omits ordering or cost is a finding. Also verify the “默认简洁” behavior on a simple factual question.
5. **N10/N12/N13 regression.** Re-run the rc.4.1 checks: path `must_include`, `data\web-artifacts` audit copy, and `rubric-final.json`; all three were confirmed in rc.4.1 and must remain green.

v1.2.1-rc.4.1 regression checks:

1. **N10: path `must_include`.** Run the rc.4 write task that asks for `workspace/notes.txt`. The guide must accept `must_include:["workspace/notes.txt"]` (64-character path limit), the exec must run, and the round must reach `review.hardcheck`/judge instead of three guide failures. An intentionally overlong path (>64 characters) must be rejected with the `pattern/regex` hint.
2. **N11: plain-text fallback.** With review-gate on and a 4B exec, ask it to write a file. If it emits `tool_call tool.fs.write {...}` in the answer, the call must be executed as `tool.fs.write` rather than shown as final prose; `tool_fs_read` / `tool_fs_write` / `tool_shell` aliases must normalize. Feedback text must include the tool-format guard. This is a recovery path, not a guarantee; record any still-unrecognized name as a finding.
3. **N12: audit artifact.** After `web.search` / `web.news` / `web.fetch`, check both `workspace\<project>\.featheagent\search\` and `data\web-artifacts\<session>\`. The tool result must carry `artifact` and `audit_artifact`; both files must be valid JSON with `untrusted:true`. A deliberately read-only `data/` must produce `persist_error`, not fail the search.
4. **N13: final rubric.** After a guide succeeds, `data\review-artifacts\<session>\` must contain a `*-rubric-final.json` with `role:"rubric-final"` and normalized `match`/`min_matches`; `review.guide.final_artifact` must point at it. If all guide attempts fail, `rubric-final` must be absent while `guide-aN` files remain.
5. **N14: model boundary.** Run the multi-task prompt with a 4B model twice and a ≥7B model twice. Record per-run scores, call counts and wall time; do not treat a single 4B drift run as a kernel regression gate.

v1.2.1-rc.3.5 regression checks:

**M1/M3/M4 first:**

1. **M1: placeholder meta item is dropped, not retried forever.** Use a real 7B and a TCP-handshake task. If the guide writes a criterion such as “forbid the placeholder from the example” or puts `<...>` / `__FILL_*__` into `must_not_include`, `review.warn` must report `已丢弃占位符/示例判据`, the remaining real items must still be evaluated, and the round must not end `degraded`.
2. **M1: array `must_include`.** A rubric item with `must_include:["SYN","ACK"]` must be accepted and settled by `review.hardcheck`; an answer missing `ACK` must fail it, not silently pass as a description item.
3. **M3: subjective item is advisory.** For a task whose guide emits “判断答案是否简洁明了”, `review.warn` must say `主观判据`, the item must not appear in `review.verdict` item ids, and `review.verdict.votes` must be 0 when no other description item exists. The round must not swing solely because of that item.
4. **M4: t6 always calls the tool.** Run S3 t6 several times: it must call `tool.fs.read` once, report the missing file, and not answer from guesswork.

**Carried over from rc.3.4:**

1. **L1: guide writes task criteria, not schema text.** Use a real 7B and the plain task `用三句话说明什么是操作系统` (no `REVIEW_*` token). `review.guide` must succeed; the rubric must not contain `这项检查什么`, `怎么核对`, `REVIEW-FINAL`, or a literal `<...>`. The round must not fail every time on `c1`.
2. **L1: artifacts.** After that round, `data\review-artifacts\<session>\` must contain `*-guide-a*.json` and, if the judge ran, `*-judge-v*-a*.json`. Each file must be valid JSON with `role` guide/judge, `raw`, and `parse_error`. `review.guide.artifact` and `review.verdict.artifacts` must point at these files.
3. **L2: no literal in feedback.** Force a `must_include` failure. `review.feedback` must say the answer did not cover the requirement in the named criterion; it must not repeat the literal phrase, and the exec must not pass by appending that phrase.
4. **K1: negative criterion stays in hardcheck.** Enable review-gate with a real 7B. Send a task whose rubric contains `must_not_include` (e.g. “no TODO/FIXME”) plus one description item. The round must not produce `evidence 不是答案原文`; the negative item must be settled by `review.hardcheck` and only the description item may appear in `review.verdict`.
5. **K1: regex criterion.** A rubric item with `regex` and `min_matches` must be accepted by guide; an invalid regex must be rejected before the exec round. Set `hardcheck.pattern_engine=regex` and confirm a `pattern` item is interpreted as a regular expression.
6. **K2: missing item reinjected.** Force a judge omission (e.g. a 4B judge or a three-item description rubric). `review.warn` must say `第 1 票第 1 次审批不合格：…缺少验收项…`, the retry must list every id, and a compliant retry must end `approved` rather than `degraded`.
7. **Votes.** Set `judge.votes=3`, enable review-gate, and run three rounds. Approval must stay stable; the system must never run two model calls at once (watch the provider log timestamps). With `judge.early_stop_on_agreement=true`, two identical votes should skip the third.
8. **K3: warm tail.** `bench --json` must include `boot_ms_p90` and `boot_sample_count=5`; the human-readable line must print P50/P90. The gate still uses P50.
9. **K4: memory note.** `metrics.env` must include `mem_load_pct` and `reliability`. Under ≥85% memory load it must include the `note`; gates must not turn red because of it.
10. **Settings coverage.** The review-gate page must show 14 fields; `judge.votes=2` must be rejected, while 1/3, `criteria_routing`, and `pattern_engine` must save and reload on both TUI and WebUI.

v1.2.1 additional checks:

1. Settings shows `provider-llamacpp`, `provider-ninfer`, `provider-lmstudio`, `provider-vllm`, and `provider-openai`; changing provider fills the corresponding default base URL unless a custom URL is already present.
2. Start a local OpenAI-compatible server (llama.cpp `--server` or NInfer). Pick the matching provider, click the model-list refresh, chat, and confirm the reply comes from the local server.
3. Fill the optional `API Key` field; confirm the local server/proxy receives `Authorization: Bearer <key>`. Clear it and confirm the header is absent.
4. Enable `三段校验 review-gate` with `provider-mock`; send `REVIEW_START`. Expect `review.guide`, at least one failing `review.verdict`, `review.feedback`, a second `review.verdict` that passes, and final answer `REVIEW-FINAL` with `chat.finished.review.approved=true`.
5. Set guide/exec/judge temperatures outside 0.2–0.5 / 0.6–1.5 / 0.0–0.2; saving must be rejected.

## 7. Known boundaries

- N2 adds `[init]` progress but **does not remove** the first-run antivirus scan time.
- N14: 4B models can drift on multi-task long flows; use a ≥7B exec model and repeat the test baseline. Single 4B runs are observational.
- Old `<workspace_root>/<session>/` empty directories are not auto-cleaned; delete manually after confirming they are empty.
- WebUI Markdown/icons were verified in a real Linux browser; TUI Markdown is unit-tested only. rc.5.2's plugin-command relay, N68 enable lifecycle and KB flow have Linux integration coverage; Windows TUI keyboard remains untested.
- N80: the rc.5.12 scale report observed `kb` crash at about 5.1 MB / 75 files during a long embedding build, with empty `stats` afterwards; a kernel restart let the remaining files finish. rc.5.13 adds WebUI warnings and recovery text; rc.5.14 adds the manual **Repair channel** action, which recycles plugin processes and re-probes the spawn channel. Neither fixes the exit-5 path or auto-restarts `kb`. Keep batches ≤50 and record `plugin.list.start_failures` if it recurs. N72 remains open.
- N81: `plugin.recover` is a recovery aid, not an N72 root-cause fix. It terminates all plugin processes (including provider/storage) and can interrupt an in-flight answer; it never runs automatically from normal chat. If the probe still reports all three spawn variants dead, only a kernel restart is known to recover.
- Markdown table rendering is covered by static embedding assertions and a Node behavior test; real Windows browser visual QA is still required and is not claimed here.
- Wine 6.0.3 smoke (temporary `bcryptprimitives` stub beside the test install, not in the package): `version` prints `FeatherAgent 1.2.1-rc.5.19 (contract 1.0)`; `doctor --root .` is `ok:true` with zero issues; a clean first start registers 12 built-ins and prints `serve ready: 1.2.1-rc.5.19`; `chat --text "Wine smoke rc.5.19"` returns `status:"ok"` (`provider-mock`); the packaged WebUI starts and prints a tokenized `127.0.0.1` URL, and the served 60,593-byte `app.js` contains `cached_tokens`, `cache_hit_pct` and `tok_s`. The packaged Windows PE reproduced the tool trim: with `tool` off, `ctx.snapshot` went `system 1011 → 674` and `tools 889 → 189` while `kb.search` stayed available; `/kb-clear` returned `already_empty:true` on an empty library, and `/kb-list` returned an empty library. Three `bench --json` runs complete at **6/8** gates each; `cold_spawn_lt_250ms` and `rss_le_15mb` are red under Wine, while boot and write pass. Warm P50 **80.823 / 79.290 / 75.565 ms**, P90 **92.871 / 91.380 / 99.279 ms**; cold P50 **405.032 / 405.891 / 406.068 ms**; RSS **18,560 / 18,688 / 18,688 KiB**; write P95 **4,753.0 / 4,668.5 / 4,776.6 µs**; assemble P95 **0.152 / 0.193 / 0.230 ms**; RPC P95 **0.339 / 0.179 / 0.368 ms**. `platform:"windows"`, `reliability:"high"`, boot gate `pass`, write gate `pass`. TUI metrics were unit-tested on Linux; Wine did not run an interactive TUI. This is a smoke result, not a Windows conclusion; the stub is **not** in the package.
- Still untested: high-DPI/Chinese rendering, real Ollama 7B/4B metrics, proxy environments, network/sync drives, 24h soak.

## 8. Artifact verification

```powershell
Get-FileHash .\FeatherAgent-ov1.2.1-V-windows-x64.zip -Algorithm SHA256
# expected: c8adeabd6dbe7f9b781abcf92cc7237b23bedf8c1db88e14eba9741ec78c356f
```

Use the release assets and manifest for the authoritative byte count/hash. All ten exes depend only on Windows system DLLs; the root contains `LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, and 12 plugin manifests including `plugins/kb/plugin.json`.
