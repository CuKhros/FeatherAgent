# FeatherAgent Troubleshooting Guide

> Applies to the **1.2.1-V** official line on `version121-V`, the historical **1.2.1-IV** line on `version121-IV`, and **1.2.1-rc.5.x** on `main`; current release **ov1.2.1-V** (embedded `1.2.1-rc.5.19`). The 1.2.1-V line ships the hardware-verified `1.2.1-rc.5.19` build unchanged, so `version` still reports `1.2.1-rc.5.19`; 1.2.1-IV keeps `1.2.1-rc.4.11`. see the added rows for rc.5.19 tool-plugin prompt trimming / `/kb-clear` / KB preflight, rc.5.18 TUI metrics / prompt-prefix cache and rc.5.17 CPU-offload GPU enforcement and sidebar snapshot merge, rc.5.16 provider token usage / cache hit rate / accurate tok/s, rc.5.15 kb switches and sidebar persistence, rc.5.14 N81, rc.5.13 N80, rc.5.12 N78/N79, rc.5.11 spawn fast fail / `start_failures` / retrieval-first, rc.5.7 explicit `Child` close / spawn trace / Job diagnostics, rc.5.5 lifecycle hardening and rc.5.4 knowledge-base metadata. Chinese: [排查手册](排查手册.zh-CN.md).
>
> Purpose: separate a FeatherAgent defect from an environment problem with the smallest possible amount of evidence. When a report is filed with the three items in §1, most cases can be located without a reproduction.

## 1. Before filing an issue: three required items

1. **Version** — the exact output of `featheragent version` (for example `FeatherAgent 1.2.1-rc.5.19 (contract 1.0)` on the 1.2.1-V line, or `1.2.1-rc.4.11` on the 1.2.1-IV line).
2. **Environment readout** — `featheragent bench --json`, at least the `diagnostics` object: `platform`, `reliability`, `boot_gate_status` / `write_gate_status`, and the raw values. On a machine where bench cannot run, state the OS build, CPU/RAM, and whether a real-time antivirus is active.
3. **The failing turn's full event log** — redirect `chat` stdout to a file and attach it. For TUI/WebUI, export the session JSONL from `data/sessions/<session>/` (or the workspace's `.featheagent` directory when the session is project-scoped).

Never attach API keys, tokens, private paths, or an unredacted home directory listing.

## 2. First triage: is the kernel actually up?

| Symptom | Meaning | Action |
|---|---|---|
| `serve` prints `serve ready: <version>` and writes `runtime/ipc/ready` | Kernel is up | Continue with §3 |
| `chat` reports `内核未就绪：未发现 .../ready` or "kernel not ready (starting)" | `serve` is still registering plugins, or was started with a different `--root` | Wait for `[init]` lines to finish; confirm both commands use the same root |
| First launch takes 1–2 minutes on Windows | Real-time antivirus scanning the plugin binaries | Wait; add an exclusion for the install root if policy allows |
| `serve` exits immediately with a port/pipe error | Another kernel owns the same runtime directory | Stop the old process or use a different `--root` |

## 3. Signal table

| Signal in the event log | What it means | Is it a defect? |
|---|---|---|
| `state=idle`, **no `chat.finished`**, client exits after 180 s | The kernel is waiting for the model backend; the backend never answered | **No — check the provider first (N60)** |
| `tool.error` → `model.retry(reason:"blocked_fallback")` → `model.message` → `chat.finished(status:"ok")` | A blocked tool (path escape or missing permission) was explained in prose | No, this is the designed blocked-turn path |
| `failed` + `finish:"tool_calls"` + zero-length answer **and a denied tool in the same turn** | The N58/N59 family: a malformed tool call escaped the fallback | **Yes — attach the full log** |
| `failed` + two `model.retry(reason:"empty_tool_name")` + a third empty-name call | N48 circuit breaker stopped a loop of nameless tool calls | No, by design |
| `finish:"length"` or `truncated:true` | The reply hit `max_output` (`Config.max_output`, default 2048) | No; raise the cap if the task needs it |
| `model.retry(reason:"tool_format")` once or twice, then `ok` | The model emitted a malformed tool call and recovered after the correction prompt | No |
| `model.retry(reason:"empty")` once or twice, then `ok` | Empty response retried at a higher temperature | No |
| `插件 <name> 未就绪: plugin crashed` right after disable → enable | N68 in rc.5.1: enable only flipped the registry and could report success without a live process | **Yes on rc.5.1; fixed in rc.5.2** — rc.5.2 starts and handshakes on enable, and returns an error instead of `enabled:true` if that fails. Restart the kernel to recover an already-stuck rc.5.1 session |
| `插件 <name> 启动失败: plugin crashed` returns after `disable → enable`, 3/3 | N68 regression reported on rc.5.3; the report traced it to plugin spawn, not retry policy | **Hardened in rc.5.4, not root-caused** — attach serve stdout/stderr, the `[plugin] ... 启动失败（第 N 次）` lines and `plugin.list.live[].last_exit`. The real Windows retest decides whether the fix holds |
| `[plugin] <name> 意外退出: ...` appears, or `plugin.list.live[].last_exit` is non-null | N70: the plugin process died (or was killed externally) | The kernel now records the exit code/time and logs it. The next call restarts the plugin through `ensure_started`; if the exit repeats, attach the stderr tail and code |
| `kb.search` succeeds, then the turn ends with `HTTP 400: the prompt is longer than the context length` | N75: FA trimmed to `context_window` but never sent it to Ollama, so Ollama used its default `num_ctx≈4,096` | **Fixed in rc.5.10H** — `context_window` is now passed to the provider and written as `options.num_ctx` for native Ollama. Verify with a 5-hit KB question and `context_window=32768`; record `ctx.snapshot.window_tokens`. The OpenAI-compatible branch does not carry `num_ctx` |
| A plugin that just failed `plugin.enable` is absent from `live[]`, but its entry is missing from `plugin.list.start_failures` | N78 in rc.5.11: the enable rollback called `unregister`, which deleted the failure that had just been recorded | **Fixed in rc.5.12** — `unregister` preserves the entry and only a successful spawn clears it. Verify the map carries `error` / `attempts` after the rollback (plus `spawn_probe` / `job` if a spawn was attempted) |
| A clean install fails its first question once with `spawn 通道不可用`; one restart makes the same `data/` work | N79: the first 12 built-in registrations plus antivirus scanning consume the first Windows spawn window | **Mitigated in rc.5.12** — `serve` warms provider/storage and the first spawn gets 6 attempts (1/2/3/5/8 s). N72 is still open; attach the serve prewarm logs and `start_failures` |
| A large `kb` build (hundreds of files) crashes around a 5 MB index; later `/kb-stats` is empty | N80: a long embedding load can leave the `kb` plugin exited (rc.5.12 saw ~5.1 MB / file 75, then empty `stats`; restart let the remaining 99 files finish). This is the same risk surface as N72, not a separate root cause | **Not fixed in rc.5.13/rc.5.14** — the WebUI warns to use batches of ≤50 files and gives a restart-and-continue path; rc.5.14 adds a manual **Repair channel** action but still does not auto-restart `kb`. Restart the kernel (or try Repair channel first), run `/kb-stats` to confirm the index count, then continue. Attach `plugin.list.start_failures` and the `kb` exit code |
| A plugin toggle fails with `spawn 通道不可用`, but the WebUI **Repair channel** action is available | N72 leaves the Windows spawn channel dead until the kernel restarts; rc.5.14 adds a manual no-restart recovery path (N81) | **Try Repair channel first** — it recycles every plugin process, clears the 60 s breaker and re-probes all three spawn variants. If the result is `ok:true`, retry the toggle without restarting; if `ok:false`, the probe still fails, so restart the kernel. Repair interrupts in-flight answers and is never called automatically. Attach the `plugin.recover` result (`ok`, `killed`, `probe`, `error`) |
| A `/kb-*` command fails with no visible detail, or `/kb-stats` returns an empty result | rc.5.13 UI gap: the error only went to the status line, so an empty stats response looked like success | **Improved in rc.5.13** — the result pane shows the error; `plugin crashed`, exit code 5, `ERROR_ACCESS_DENIED`, spawn-channel/not-ready errors and empty `/kb-stats` append a restart-and-continue hint. If the hint appears, treat it as possible N80/N72 and collect `start_failures` |

| `spawn 通道不可用 … 已跳过重复启动，请重启内核` appears within ~1 s, and `plugin.list.start_failures` carries `attempts:0/1` plus `spawn_probe` / `job` | N76 mitigation in rc.5.11: `spawn_probe` found all three Windows spawn variants failing, so the host stops retrying instead of spending ~68 s per question | **Restart the kernel**; this is N72's daily-use symptom, not a new root cause. After restart, `plugin.selftest` must recover. Attach `start_failures` and the probe string |
| Normal questions are answered from model memory; `kb.search` is rarely called even though `kb` is enabled | N77: the retrieval trigger policy was too weak (rc.5.10H measured 1/12) | rc.5.11 makes the system prompt and tool description retrieval-first. If it still does not retrieve, attach the question, tool list and event chain; do not classify it as a crash |
| A plugin stays `stopped`, `start_error` has `attempts:4`, or a plugin that was never started fails with `io: plugin crashed（退出码 5）`, empty stderr and ~142 ms | N72/N73/N74: the whole spawn path can fail with Windows `ERROR_ACCESS_DENIED`; rc.5.7 proved the failure is create-then-exit and closed every post-create `Child`. The rc.5.8 retest failed old `data/` at the first toggle but passed clean `data/`; the rc.5.4–rc.5.8 bisection then passed the same old `data/` on all five versions and three consecutive rc.5.8 kernels, so the trigger is **intermittent**, not deterministic old data. The knowledge-base test adds a load-shaped lead: all three plugin crashes followed a 259-chunk build, a 9.2 MB index load or a 9.2 MB import. rc.5.9 widened exit-5 retries to 1/2/3 s; rc.5.10H adds `spawn_probe` to `plugin.selftest` and `start_failure`, records the Job snapshot, probes after the first exit 5, and may switch to `DETACHED_PROCESS` / `CREATE_BREAKAWAY_FROM_JOB`; rc.5.11 fast-fails for 60 s and adds top-level `start_failures` | **N72 remains open; rc.5.9/rc.5.10H/rc.5.11 are diagnostic narrowing or mitigation, not a root-cause fix.** Attach `plugin.selftest` (`exit.code`, `stderr`, `closed_attempts`, `job.pid`, active/total/terminated), `start_failure` (`child_closed` and the new `spawn 探测` text), serve `[init] 修复内置插件 …` / `[plugin] …` lines and `spawn-trace` lines. Probe says `ok（CreateProcess 可用）` → the failure is in the plugin loader before `main`; probe fails → the OS/Job/security software blocks every child. Try the old `data/` on a clean kernel and a clean `data/` as the control; add the heavy-KB sequence from the Windows guide. Only the old-data same-kernel two-round soak closes N72 |
| Export JSON has `app_version` equal to the build, `embedding.normalized:true`, no `normalization` | N71 fixed: metadata is now canonical | No; old bundles with `normalization` are converted on import |
| A normal `tool.*` call returns `tool.failed: plugin crashed`, and a kernel restart clears it | N69 in rc.5.2 and earlier: a crash wrapped as RPC `-32000` did not trigger the tool-side restart | **Fixed in rc.5.3** — crash-like failures restart the plugin and retry once. If the retry still fails, attach the plugin stderr. Business errors (missing path, etc.) remain `tool.error` |
| `/kb-import` reports a dimension mismatch or zero vector | The bundle's model/dimension differs from the current one, or the vectors are corrupt | Restore the bundle's model/dimension and import again; import never calls the embedding endpoint. The old index is auto-backed up as `index.json.bak-<UTC>` |
| `/kb-export` reports a path escape or missing parent | The output must stay inside the current project workspace and its parent must exist | Use the default `kb-export.json`, or create a directory inside the workspace first |
| Disabling the `tool` plugin still leaves `tools_tokens` high, or the model still sees `tool.fs.*` / `web.*` | rc.5.18 report: tool schemas were injected independently of the plugin state; live no longer had `tool`, but `tools_tokens` stayed 889 | **Fixed in rc.5.19** — `tool` off filters every non-`kb.*` tool and removes the generic tool rules from the system prompt; only `kb.search` remains. Re-enable `tool` if you need file/command/web tools |
| `/kb-clear`, `/kb-list` or `/kb-stats` says `未选择向量模型` | Pre-rc.5.19 ran the embedding preflight for almost every kb command, although these commands do not embed | **Fixed in rc.5.19** — only `kb-add` and `kb-search` preflight. Clear/list/stats/remove/export/import work with an empty model |
| The knowledge base needs a one-step reset | There was no bulk clear; removing files one by one was the only option | Use `/kb-clear`. It backs up a non-empty index to `index.json.bak-<UTC>` first, empties files/chunks, and on an already-empty library returns `知识库已经为空，无需清空` without another backup |
| `plugin.degraded` or `provider 崩溃` | The provider plugin crashed or was restarted after repeated failures | Usually environment/provider; report with the plugin log |
| `路径越界：不允许访问项目工作区外的路径` | `tool.fs.read` / `write` / `list` refused a path outside the workspace | No; grant the tool or move the file into the workspace |
| `未获授权（not_allowed）` | The tool is not in `--allow` / Settings permissions | No; authorize the tool if intended |
| `bench` shows `boot_gate_status:"advisory"` | Gate passed but the host reliability is medium/low | No; `advisory` is not a failure |
| `bench` shows `cold_spawn` red only on a busy machine | `cold_spawn_limit_ms` is 250 ms on Windows; load spikes can exceed it | No; rerun on an idle machine before reporting |
| Wine bench 6/8 | Wine adds process/DLL overhead; Windows thresholds do not apply | No; Wine is not a Windows baseline |

## 4. The 180-second / idle signature (N60)

This is the most common false alarm. The pattern is:

```text
stderr: session <id> state=idle
error: 180s 内未收到 chat.finished
exit=1
```

The session is idle because the kernel is blocked on the model call; no `chat.finished` can be emitted until the provider answers or the request times out. The kernel is not hung in its own code.

Check the backend directly:

```bash
# Ollama reachable and responsive?
curl -s http://127.0.0.1:11434/api/tags
# Time a minimal generation (replace the model name)
time curl -s http://127.0.0.1:11434/api/generate \
  -d '{"model":"qwen3.5:4b","prompt":"hi","stream":false}'
```

If `/api/generate` does not return, restart the backend (Ollama service or the OpenAI-compatible server), then rerun the same prompt. In the rc.4.11 retest, three consecutive 180 s timeouts and a kernel restart did not help; after restarting Ollama the same prompt passed 8/8.

Only file an issue if the backend answers quickly **and** the kernel still never emits `chat.finished`.

## 5. Capturing evidence

Windows PowerShell:

```powershell
.\featheragent.exe version | Tee-Object -FilePath version.txt
.\featheragent.exe bench --json | Out-File -Encoding utf8 bench.json
.\featheragent.exe doctor --job | Out-File -Encoding utf8 job.json
# With serve running, use the WebUI 自检/Self-test button (RPC plugin.selftest).
# Record closed_attempts, reaped and job.pid as well as active/total/terminated.
.\featheragent.exe chat --root . --session diag --text "..." *> chat.log
```

Linux:

```bash
./featheragent version | tee version.txt
./featheragent bench --json > bench.json
./featheragent chat --root . --session diag --text "..." > chat.log 2>&1
```

Attach `version.txt`, `bench.json`, `job.json`, and `chat.log`; for N72 also attach the serve stdout/stderr and `plugin.list.live[]` if available. `bench.json` alone usually identifies platform-specific gate questions; `chat.log` alone usually identifies model-loop questions.

## 6. FAQ

**Q: The client says 180 s without `chat.finished`, but `serve` is running. Is the kernel dead?**
A: Check the backend first (§4). `state=idle` + no `chat.finished` is the signature of a stuck model call, not a kernel deadlock.

**Q: `bench` shows a red gate on Windows. Is the build broken?**
A: Look at `diagnostics`: `boot_gate_status:"fail"` means the raw gate is false; `advisory` means the gate passed but the host is not trusted. A single red `cold_spawn` on a loaded machine is an environment result — rerun idle. Wine numbers are never a Windows conclusion.

**Q: The model answers with `无法完成这次访问：…` instead of reading my file.**
A: The file is outside the workspace or the tool is not authorized. Move it into the workspace, or grant `tool.fs.read` / `tool.fs.write`.

**Q: A turn ends `failed`, but the answer area is empty.**
A: Check whether the same turn contains a denied tool. If yes, this is the N58/N59 class and should not happen on the 1.2.1-IV line — attach the log. If no blocked tool exists, the failure is the documented model-format path (N48/N59 boundary).

**Q: Can I run the official version and main side by side?**
A: Yes. `version121-IV` is the official patch line; `main` continues new development. They are separate branches/worktrees and separate build outputs.

**Q: I enabled kb CPU offload. Why are builds/retrieval slower, why does `ollama ps` still show VRAM use, or why does `kb-add` fail with `os error 5` before embedding?**
A: CPU offload reloads the embedding model on CPU, so a slower first enable and slower builds are expected. Ollama decides when to release the old runner; restart Ollama or run `ollama stop <embedding-model>` and retry if needed. On an OpenAI-compatible endpoint (including `/v1`) the setting is rejected explicitly, which is expected. `os error 5` during index replacement happens **before** the embedding request; a sandbox or file-permission policy is blocking the write, not CPU offload. Rule the file write out first; if the proxy sees no `/api/embed`, the offload path was never reached.

**Q: The sidebar tok/s is exact or approximate, and why does it differ from an external stopwatch?**
A: When the provider returns `eval_duration` (Ollama) the sidebar shows an exact value without `≈`, computed from `output_tokens × 1e9 / eval_duration_ns`. Without provider timing it falls back to the first-token-to-end wall clock and adds `≈`. `elapsed_ms` covers the whole model request including the thinking phase, but not context assembly, tool execution or review, so it is normally shorter than the full chat turn. Use `bench --json` or provider logs for benchmarking.

**Q: The sidebar shows `—` for input, cached or hit rate. Is that a bug?**
A: No. Unknown values are deliberately `null` and rendered as `—`; they are not zero. Ollama 0.33.3+ reports `prompt_eval_cached_count` on native chat/generate, and its OpenAI-compatible endpoint reports `usage.prompt_tokens_details.cached_tokens`; llama.cpp/LM Studio-style `timings.cache_n` is also accepted. A reported `0` is a real miss and renders as `0.0%`. If the provider reports the fields but every value is `—`, attach the `model.done` event and `ctx.inspect`.

**Q: TUI does not show tok/s or token rows at all.**
A: Fixed in rc.5.18. `ctx.inspect` already carried the fields, but the TUI right context panel never rendered them. Both `featheragent-tui` and `featheragent-tui-en` now show tok/s + elapsed, then input/output/cached/hit rate. `0` is shown as `0`; `null` or a missing field is `—`.

**Q: Cache hit rate is still 0 on the second turn.**
A: The first turn is a cold prompt and normally reports 0. rc.5.18 fixed the reason later turns also missed: Ollama merges every `role=system` message into one system block, so the old dynamic task_state / skills / memory / cards changed the block every turn. Only the stable base prompt and tool definitions stay in `system` now; per-turn context is a `[runtime_context]` user message. If the second turn is still 0, first check whether a direct Ollama call with an identical prefix also returns `prompt_eval_cached_count=0` — the rc.5.18 report measured exactly that on Ollama 0.40.19, so 0 is faithful provider data, not an FA parser error. The WebUI cache value carries a tooltip explaining this. Attach the `model.done` event and the raw Ollama final frame.

**Q: The hit rate looks impossible, or cached is larger than input.**
A: The kernel clamps cached to input before computing `cached / input × 100`. If a provider reports cached independently, the displayed rate is capped at 100%; the raw provider frame is still the place to check for a provider-side inconsistency.

**Q: CPU offload is off, but `ollama ps` shows the embedding model on CPU.**
A: rc.5.17 and later send `options.num_gpu:999` on Ollama native `/api/embed` when the switch is off, so Ollama must fully offload to GPU or fail. If it still shows `100% CPU`, first check that the build is rc.5.17+ and the kernel was restarted after saving; then capture the `/api/embed` request body (a local proxy is enough) and `ollama ps`. If VRAM is insufficient, the expected result is a readable failure with the CPU-offload-off hint, not a successful CPU build. For OpenAI-compatible endpoints there is no per-request placement field; the switch only controls Ollama native requests.

**Q: The sidebar is empty after switching sessions or restarting.**
A: It restores from `data/sessions/<id>/sidebar.json`. If that file was deleted, the session directory was cleaned, or the session is new, it shows “no snapshot yet”. A message or context assembly rewrites it; a write failure never blocks chat. rc.5.16 writes the file after metrics and before `chat.finished`, so even a CLI that exits immediately should leave a complete snapshot. rc.5.17 merges the current snapshot over the existing file, so a basic turn-assembly write cannot erase earlier metrics, and compaction preserves them. If the file exists but lacks `input_tokens` / `cached_tokens` / `cache_hit_pct`, the provider did not report them (`null`) rather than the fields being dropped. If the write itself fails, stderr contains `[sidebar] 写入` after three retries.

## 7. What not to report

- Unsupported platforms (macOS, arm64, Windows x86) — no artifacts exist.
- The by-design `failed` path with malformed calls and **no** blocked tool, unless it also loses a user-visible answer after a blocked tool.
- Bench numbers measured under Wine, in a VM, or while another build is running, presented as Windows results.
