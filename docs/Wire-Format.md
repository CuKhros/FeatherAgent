# FeatherAgent Frontend Contract · Wire Format v1.0

> Applies to FeatherAgent **ov1.2.1-V** (embedded `1.2.1-rc.5.19`; contract API `1.0`).
> This document describes **the bytes actually on the wire**, not a design draft. Any third-party frontend (Python / Node / Go / C# / WebSocket bridge) should implement this rather than guessing framing.

## 1. Transport endpoints

| Platform | Endpoint | Notes |
|---|---|---|
| Windows | named pipe `\\.\pipe\featheragent-<hash>` | default DACL allows same user; `PIPE_REJECT_REMOTE_CLIENTS` |
| Linux / macOS | Unix domain socket `<root>/runtime/ipc/featheragent.sock` | mode `0600` |

After a successful bind, the server writes the **actual endpoint** to:

```text
<root>/runtime/ipc/endpoint
```

Examples:

- Windows: `\\.\pipe\featheragent-a49fcfef058c3da5`
- Unix: `/home/user/fa/runtime/ipc/featheragent.sock`

Third-party frontends should read this file rather than reimplement the `blake3` pipe-name derivation.

Two startup state files also exist:

```text
<root>/runtime/ipc/starting   # serve began initializing; JSON has pid/version/started_at_unix_ms
<root>/runtime/ipc/ready      # endpoint bound and connectable; JSON has endpoint/pid/version
```

`starting` present without `ready` means the kernel is starting, not that the channel is broken. `chat` waits up to 5 s and prints "kernel not ready (starting, about Ns)"; third-party frontends should do the same instead of reporting `ENOENT`. On startup failure/exit, `starting`, `ready`, and `endpoint` are cleaned up.

## 2. Framing: 4-byte little-endian length + body

**Every frame** (request, response, event notification):

```text
+----------------+--------------------------------+
| u32 LE length  | body (length bytes)            |
+----------------+--------------------------------+
```

- `length` is the **body byte count**, excluding the 4-byte header.
- Maximum **64 MiB** (67,108,864 B). Larger frames close the connection with `frame too large`.
- No newline delimiter, no `Content-Length:` LSP header, no big-endian u32. The four failed probes in reports were framing/encoding mismatches, not a silent server.

### 2.1 Body encoding

Selected by a server startup flag and **fixed for the connection lifetime**:

```bash
featheragent serve --codec msgpack   # default
featheragent serve --codec json      # debug / reference client
```

| codec | body encoding | typical first byte |
|---|---|---|
| `msgpack` (default) | MessagePack **named map** (field names as keys, not arrays) | `0x83` / `0x84` etc. `fixmap` |
| `json` | UTF-8 JSON object | `0x7b` (`{`) |

> **The server's `--codec` decides both request and response encoding.** The client must send and decode with the same codec. The v1.1.1 bug was `--codec json` affecting reads while writes stayed MsgPack; fixed in 1.1.2, and `initialize.result.codec` now reports `json` or `msgpack` truthfully.

`initialize` example (JSON codec):

```json
{"jsonrpc":"2.0","id":1,"result":{
  "version":"1.2.1-rc.4.11","contract":"1.0","transport":"pipe",
  "codec":"json",
  "paths":{"install_root":"...","data":"...","workspace":"...","runtime":"..."}
}}
```

## 3. JSON-RPC 2.0 envelope

Request:

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}
```

Success:

```json
{"jsonrpc":"2.0","id":1,"result":{...}}
```

Error:

```json
{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"..."}}
```

Event notification (no `id`, server-initiated):

```json
{"jsonrpc":"2.0","method":"event","params":{
  "kind":"model.delta","payload":{"session":"cli","text":"...","first":true},
  "seq":4,"ts":1795331532077826435
}}
```

- `seq` is a per-connection monotonically increasing event number.
- `ts` is a Unix nanosecond timestamp (integer).

## 4. Handshake order (must follow)

1. Connect to the endpoint.
2. Send `initialize`, wait for the response; a 3-second client timeout is recommended.
   - A timeout usually means the kernel is not running, the endpoint file is stale, or the codec does not match so the server cannot parse frames.
3. Send `session.create` (`params.session` optional, defaults to `cli`).
4. Send `event.subscribe` (optional `kinds` array; omit for all).
5. Send `chat.send` (`params.text` required; `params.session` must match step 3).
6. Read frames in a loop and handle `method == "event"` until `params.kind == "chat.finished"` **and** its `payload.run` equals the `run` returned by your `chat.send`. Do not treat another run's finish as your own.

### 4.1 Minimal Python client (JSON codec)

```python
import socket, struct, json

def send(sock, obj):
    body = json.dumps(obj, ensure_ascii=False).encode()
    sock.sendall(struct.pack("<I", len(body)) + body)

def recv_exact(sock, n):
    out = b""
    while len(out) < n:
        b = sock.recv(n - len(out))
        if not b:
            raise EOFError
        out += b
    return out

def recv(sock):
    n = struct.unpack("<I", recv_exact(sock, 4))[0]
    return json.loads(recv_exact(sock, n))

s = socket.socket(socket.AF_UNIX)
s.connect("/path/to/runtime/ipc/featheragent.sock")
send(s, {"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})
print(recv(s))
```

On Windows, Python can use `open(r'\\.\pipe\featheragent-...', 'r+b', buffering=0)`; read/write the same "4-byte LE length + body". Do **not** use `readline()`.

## 5. Method set (contract 1.0)

| Method | Purpose | Key params |
|---|---|---|
| `initialize` | handshake, returns version/paths/actual codec | none |
| `system.info` | kernel state, warnings, gates | none |
| `session.create` | create/reuse a session | `session` (optional), `workspace` (project name, optional) |
| `session.list` | list sessions | none |
| `session.resume` | resume an existing session | `session` |
| `session.fork` | fork a session | `session`, `as`, `from_seq`, etc. |
| `event.subscribe` | subscribe to events | `kinds` (optional string array) |
| `chat.send` | send user text, stream events | `text` required, `session` |
| `chat.stop` / `chat.cancel` | emergency stop preserving context / compatible alias | `session` |
| `chat.inject` | insert steering during a run (interrupt then continue) | `session`, `text` |
| `tool.confirm` / `tool.deny` | confirm/deny a pending tool | `token` (from `tool.confirm_request`), `allow` |
| `ctx.inspect` | inspect context assembly | implementation-defined |
| `context.compact` | manually compact old turns into a checkpoint | `session` |
| `workspace.list` / `workspace.create` | list/create project workspaces | `name` (create only) |
| `search.status` | web-search configuration state (does not validate the key) | none |
| `config.get` / `config.set` / `config.replace` | read/modify runtime config | `config.get`: no params for full config; `path` accepts `temperature` or `/temperature`, returns `{value, config}`. `config.set`: `{patch}` or `{path,value}`. `config.replace`: `{config}` full replacement |
| `provider.models` | read provider model list | `provider`, `base_url`, `model` (all optional) |
| `storage.stats` / `storage.gc` | storage stats/GC | none |
| `plugin.list` | plugin inventory | none |
| `plugin.enable` / `plugin.disable` | enable/disable plugin | `name` |
| `plugin.install` | install plugin | `path` (absolute directory containing `plugin.json`) |
| `plugin.settings` | read a plugin's declared settings schema and values | `name` |
| `plugin.commands` | list TUI commands declared by enabled plugins | none |
| `plugin.command` | relay a TUI slash command to the plugin that declared it | `command`, `args` (string only), optional `plugin`, optional `session`/`workspace` |
| `plugin.selftest` | start a temporary probe, complete `initialize`, terminate it, and return spawn/Job diagnostics | none |
| `plugin.recover` | recycle every plugin process, clear the dead-spawn-channel breaker and re-probe the Windows spawn channel without restarting the kernel (additive, rc.5.14) | none |
| `file.attach` / `file.prepare` | upload or resolve a local attachment; returns the model-facing path | `path`, or `name` + `data_base64`; `file.attach` accepts optional `session` |

Full parameter details live in `src/server/mod.rs::dispatch`; this document locks down the **transport** so third parties do not get stuck on framing. Tool calls have no standalone RPC: the model/session triggers them through `chat.send`, and results return as events. `model.message.finish` may be `tool_calls`, followed by `tool.call` / `tool.result`. Business errors (path escape/missing args/file not found) are `tool.error`; only plugin crash/timeout/IO are `tool.failed`; such a failure first restarts the plugin and retries once, and only a failed retry emits the terminal `tool.failed`; three consecutive technical failures emit `tool.degraded`. Providers must put structured tool calls into the `done` event, not just concatenated text.
> **Consumer note (N56):** `tool.result` means "the call finished and returned a value" — success, or a structured denial with `denied:true`. A failed call never arrives as `tool.result`: business failures are `tool.error` (path escape, missing argument, missing file) and technical failures are `tool.failed` (plugin crash, timeout, IO; the kernel first restarts and retries once, and only a failed retry is terminal). A front end that renders only `tool.result` will silently drop those failures, so subscribe to all three; a `tool.call` with no terminal event means the call is still running.


### 5.1 Tool confirmation and denial (v1.1.4)

- When a dangerous tool needs confirmation, the kernel broadcasts a **notification** `tool.confirm_request` with `session` / `token` / `tool` / `risk`, plus (v1.2.1-rc.3.1) `arguments` (the exact JSON the model produced) and `preview` (a human-readable rendering: `$ <command>` then remaining params for `tool.shell`, pretty JSON otherwise, truncated at 4 KB). Frontends should show `preview` and must tolerate its absence (older kernels).
- The frontend replies with `tool.confirm` (`{"token":"...","allow":true}`) or `tool.deny` (`{"token":"..."}`).
- A denial emits `permission.denied` plus a structured `tool.result`: `{"denied":true,"result":{"error":"permission_denied","reason":"user_denied|confirm_timeout","tool":"..."}}`, so the model can explain it next round.
- The `chat` command supports `--allow <tool,...>` / `--yes`; otherwise it denies immediately by default (`--confirm-timeout` keeps a human window).
- An empty-response retry emits `model.retry` (`attempt` / `reason` / `temperature`); still failing → `chat.finished status=failed`.

### 5.2 Settings and model discovery (v1.1.7)

Frontend settings use this path; do not edit `config.json` directly:

```json
// 1) read
{"method":"config.get","params":{}}
// → {"provider_plugin":"provider-ollama","base_url":"...","model":"qwen3.5:4b",
//    "temperature":0.7,"context_window":8192,"max_turns":6,"auto_allow_safe":true,
//    "workspace_root":"",...}

// 2) discover models (Ollama /api/tags; OpenAI-compatible /v1/models)
{"method":"provider.models","params":{"provider":"provider-ollama","base_url":"http://127.0.0.1:11434","model":"qwen3.5:4b"}}
// → {"provider":"provider-ollama","models":["qwen3.5:4b","..."],"probe":{...}}
// models are de-duplicated; failure still returns 200: {"provider":"...","models":[],"error":"..."}; allow manual entry

// 3a) save one field (atomic read-modify-write; recommended for scripts/multi-frontend)
{"method":"config.set","params":{"path":"temperature","value":0.6}}
// → {"config":{...full new config...}}

// 3b) save multiple fields (only changed fields; used by WebUI/TUI)
{"method":"config.set","params":{"patch":{
  "provider_plugin":"provider-ollama","model":"qwen3.5:4b","temperature":0.6,
  "context_window":8192,"max_turns":6,"auto_allow_safe":true
}}}
// → {"config":{...full new config...}}

// 3c) full replacement (migration/import)
{"method":"config.replace","params":{"config":{...full Config...}}}
```

- `config.set` / `config.replace` run under the kernel config lock: read → modify → validate → temp file + atomic replace → update memory → `config.changed`. Concurrent saves from two frontends cannot overwrite each other. `config.set` `path` accepts `temperature` or `/temperature`; unknown fields return `-32602`.
- Only `config.replace` means full replacement; never treat a `config.set` patch as replace.
- Temperature 0.0–2.0; `context_window` 512–131072; `max_turns` 1–32; `provider_plugin` must be registered or the server returns `-32602`.
- Empty-response retry stays at `temperature=0.7`, independent of user settings.
- Empty `workspace_root` means `<install root>/workspace`; relative paths resolve against the install root, absolute paths may point outside. It is a **project container**, not a per-session sandbox: `<workspace_root>/<project>/` is the workspace. It is a **startup-time config**: `config.set` persists and returns immediately, but the running kernel does not hot-migrate; restart `serve`.
- Each project workspace owns `<workspace_root>/<project>/.featheagent/{worklog.md,memory.md,README.md}` (existing content is not overwritten). The kernel appends worklog entries (real UTC time, goal, tools, state); models never write timestamps. No `.featheagent` is created at the container root.
- Sessions may bind a project with `workspace`; old logs without a workspace fall back to `default`. Tool paths `workspace/xxx` and `xxx` both land in the current project root.
- `ctx.inspect` is diagnostic and does not guarantee a session lock: when busy it returns `state:"busy"`, `snapshot:null`; do not treat that as a failed turn.

### 5.3 Plugin management (v1.1.7)

Plugin management is entirely RPC; do not edit `data/plugins/registry.json`:

```json
// list: registry is the registry, live is runtime state
{"method":"plugin.list","params":{}}
// → {"registry":[{"name":"tool","program":"...","args":[],"category":"tool",
//                 "enabled":true,"blake3":"..."}],
//    "start_failures":{"kb":{"at_ms":...,"attempts":1,"error":"...","child_closed":false,...}},
//    "live":[{"name":"tool","state":"ready|stopped","manifest":{...}}]}

// install: path is an absolute directory containing plugin.json
{"method":"plugin.install","params":{"path":"D:\\plugins\\my-tool"}}
// → {"installed":{"name":"my-tool","program":"...","enabled":true,...}}

// enable/disable: sync registry and running process
{"method":"plugin.enable","params":{"name":"my-tool"}}
{"method":"plugin.disable","params":{"name":"my-tool"}}

// settings: the plugin declares the schema, the kernel relays it verbatim
{"method":"plugin.settings","params":{"name":"review-gate"}}
// → {"name":"review-gate","root":"review_gate","title":"...","description":"...",
//    "fields":[{"key":"max_rounds","label":"Max rounds","type":"int",
//               "default":2,"min":1,"max":5,"step":1}, ...],
//    "values":{"enabled":false,"max_rounds":3,...},
//    "defaults":{...}}
```

- A successful `plugin.install` with an enabled plugin registers the spec immediately; `plugin.enable` re-registers and starts on demand; `plugin.disable` terminates the running process.
- `plugin.list.registry` can drive dynamic sidebars; `live.state=ready` means running, `stopped` means on-demand.
- `plugin.list.start_failures` is a host-level map `{plugin_name: PluginStartFailure}` and survives disable/remove, unlike `live[].start_failure`. It lets a frontend show why a plugin failed even after it left `live[]`.
- Plugin manifest `api` must satisfy `>=1.0 <2.0`; otherwise installation fails.
- `manifest.settings` (optional, v1.2.1-rc.3; extended in v1.2.1-rc.3.1) is the only source of plugin settings UI:
  - `root` — config path holding these fields (default `plugin_settings.<name>`);
  - `title` / `description` — shown above the form;
  - `fields[]` — `key`, optional absolute `path` (to point at an existing top-level key), `label`, `type` (`bool|int|number|string|enum` only), `default`, `description`, `placeholder`, `min`, `max`, `step`, `options`, `options_source` (`""` or `"models"`), `allow_custom`, `secret`.
  - `options_source:"models"` does not mean the kernel resolves the list: the kernel relays the declaration only. Frontends call the existing `provider.models` RPC and render a picker; `allow_custom:true` means a value outside the list must still be accepted (a model name the service does not report).
- A plugin that declares no settings still appears in `plugin.list`; `plugin.settings` returns a business error (“plugin X declares no settings”). Frontends should fall back to the manifest summary plus the enable toggle.
- Writes go through `config.set` with the expanded paths (`<root>.<key>`). The kernel validates type/range/enum and rejects undeclared keys under `plugin_settings.<name>`; first write to a declared path creates missing parents. `plugin.settings.values` returns the declared default when a field is missing or `null`, so a frontend can save immediately; `defaults` carries the same defaults. Frontends must not hard-code plugin field names — render from `plugin.settings`.
- `registry[]` entries carry `settings` (the same schema) so a sidebar can be built before any plugin process starts.
- `manifest.tui_commands` (optional, v1.2.1-rc.5) declares extra TUI slash commands: `name` (no `/`, ASCII letters/digits/`-`/`_` only), `usage`, `description`. Declarations are sanitized and deduplicated at install/scan time and persisted in `registry[]`. The TUI lists them through `plugin.commands`, which returns only **enabled** plugins, and sends unmatched slash commands through `plugin.command`; the kernel finds exactly one declared owner, starts it on demand and calls the plugin method `tui.command` with `{command,args,workspace,data,install_root,settings}`. The plugin returns `{text?,...}`; `result.text` is displayed verbatim. `args` must be a string; arrays and objects are rejected with `-32602` instead of being coerced to an empty string. Fixed built-in commands always win; duplicate declarations across plugins are rejected unless `plugin` names the owner. Unknown commands are not forwarded.

Example:

```json
{"method":"plugin.commands","params":{}}
// → {"commands":[{"plugin":"kb","name":"kb-add","usage":"/kb-add <path>","description":"..."}]}

{"method":"plugin.command","params":{"command":"kb-list","session":"s1"}}
// → {"ok":true,"plugin":"kb","command":"kb-list","result":{"text":"...","files":[...]}}
```

### 5.4 Tool error events

| kind | Semantics | Counts toward breaker? | Frontend advice |
|---|---|---|---|
| `tool.result` | success, or structured permission denial (`denied=true`) | no | show result; red for denial |
| `tool.error` | business error (path escape/missing arg/file missing) | **no** | show "business error"; model receives a tool message |
| `tool.failed` | plugin crash/timeout/IO | yes (by tool name) | show "plugin failure"; after 3, show breaker |
| `tool.degraded` | tool tripped after 3 consecutive technical failures | — | tool removed from later schemas; system hint forbids `tool_call` syntax |

## 6. Error codes

| code | Meaning |
|---|---|
| `-32601` | method not found |
| `-32602` | invalid params |
| `-32603` | internal kernel error |
| `40301` | observer is read-only; write forbidden |
| `40401` | session not found |
| `42901` | budget/quota exceeded |
| `50201` | plugin call failed |
| `40901` | resource busy (e.g., single-client capability held) |

## 7. Multi-client and disconnect semantics

(1.1.2; 1.1.3 cancel; 1.1.4 confirmation; 1.1.5 settings; 1.1.7 plugins/workspace; 1.1.8 stop/steer/compact/search)

- Windows named pipes use **overlapped I/O + one handle per connection**, so reads and writes do not block each other.
- If `accept` sees a client connect and immediately disconnect (`ERROR_NO_DATA`), the instance is reset and an error returned; `Server::run` continues accepting and does not permanently occupy the instance.
- A client read thread treats `ERROR_BROKEN_PIPE` / `ERROR_PIPE_NOT_CONNECTED` as EOF.
- WebUI / TUI / third-party clients can connect concurrently; events are pushed per connection.
- A single-client write operation (some governance actions) may still return `40901`; that is contract semantics, not a pipe deadlock.
- Since 1.1.3, if a session is `Assembling` / `Generating` / `ToolExecuting` when the connection drops, the kernel cancels the request, emits `tool.cancelled` (`reason=client_disconnect`), and releases the session holder; `Cancelled` / `Failed` allow the next `chat.send` to re-enter.

## 8. Compatibility boundary

- `--codec json` is a **debug/reference** capability; WebUI and TUI use MsgPack, so default `serve` is enough.
- A third party choosing JSON must start the server with `--codec json` and verify `initialize.result.codec`; do not send requests if they differ.
- Framing/limit/method set belong to contract `1.0`; new methods are additive, and breaking changes bump `CONTRACT_API`.

### 5.4 Project workspace, stop/steer, compact, and web search (v1.1.8)

```json
// project container: root is the container, workspaces are direct children
{"method":"workspace.list","params":{}}
// → {"root":".../workspace","workspaces":[{"name":"default","path":".../default",
//    "has_agent":true,"has_hidden":false}]}

{"method":"workspace.create","params":{"name":"proj-a"}}
// → {"ok":true,"name":"proj-a","path":".../workspace/proj-a","workspaces":[...]}

// session binds a project
{"method":"session.create","params":{"session":"s1","workspace":"proj-a"}}
// → {"session":"s1","workspace":"proj-a"}

// emergency stop: keeps generated text; status=stopped (chat.cancel returns cancelled)
{"method":"chat.stop","params":{"session":"s1"}}
// → {"ok":true,"preserve_context":true}

// in-turn steer: only while running
{"method":"chat.inject","params":{"session":"s1","text":"don't edit code yet, list a plan first"}}
// → {"ok":true,"during_turn":true}

// manual compact: at least two ChatFinished; keeps the last two complete turns
{"method":"context.compact","params":{"session":"s1"}}
// → {"ok":true,"summary":"...","covers_until_seq":42,"compacted_events":30,
//    "before_chars":9000,"after_chars":600}

// web-search state (configured only means the env var is non-empty)
{"method":"search.status","params":{}}
// → {"provider":"deepseek","base_url":"https://api.deepseek.com",
//    "key_env":"DEEPSEEK_API_KEY","configured":false,"count":5,
//    "billing":"Search/Fetch billed per successful request, 5 CNY / 1000"}
```

### 5.5 File attachments (v1.2.1-rc.4)

`file.attach` and `file.prepare` are dispatched by the same `src/server/mod.rs` handler. WebUI calls them over HTTP RPC (`POST /rpc`, JSON) because the WebSocket frame limit is still 1 MiB; TUI uses the normal MsgPack connection. Either `path` (local, canonicalized) or `name` + `data_base64` (browser upload) is accepted; an empty object is invalid.

```json
{"method":"file.attach","params":{"name":"note.txt","data_base64":"aGVsbG8="}}
// → {"path":".../workspace/default/uploads/...-note.txt","copied":true,
//    "source":"upload","name":"note.txt","bytes":5}
```

A local file inside the install root returns `copied:false` and its canonical path; an outside file is copied to the default workspace. Browser bytes always land in the default workspace. The model receives only `result.path`, never the browser path or the outside source.

- `chat.finished.status` adds `stopped`; old clients should treat both `stopped` and `cancelled` as "stopped by the user". Partial output is preserved as `model.message(finish=interrupted)`.
- 1.2.1-rc.4.11: no wire change. The conditional `model.retry(reason:"blocked_fallback")` also covers a turn that already retried a tool-format failure and then ends with a differently worded error (for example `finish=length`) while a denied tool exists. Shape and fields are unchanged; `error` carries the terminal provider message. `chat.finished` is `ok` with a written `model.message`. A turn with no blocked tool still reports `failed`.
- 1.2.1-rc.4.10H: no wire change. `model.retry(reason:"blocked_fallback")` now also fires when a turn that already has denied or failed tool calls ends with a tool-format error (provider `error` frame) instead of a reply; the event keeps its shape and puts the provider message in `error`. `chat.finished` becomes `ok` with a written `model.message` instead of `failed`. A turn with no blocked tool and only malformed calls still fails.
- 1.2.1-rc.4.F: no wire change. `model.retry(reason:"blocked_fallback")` is **conditional**: it is emitted only when a turn with denied or failed tool calls would otherwise end with no text and no tool calls; if the model answers in its own words, no such retry appears. The kernel-written `无法完成这次访问：…` message follows the same condition. Consumers must not treat the absence of `blocked_fallback` as a failure.
- 1.2.1-rc.4.E: no new frame, endpoint, event kind, error code or field. `model.retry` keeps its shape and adds the reason value `blocked_fallback` when a turn whose tools were all denied or failed would otherwise end with no answer; the kernel then emits a `model.message` with a plain-text explanation and finishes `ok`. `permission_denied` hint text changed and path escapes now always answer `路径越界：不允许访问项目工作区外的路径`; both are existing string fields. `tool.result` / `tool.error` / `tool.failed` semantics are unchanged and now documented above (N56).
- 1.2.1-rc.4.D: no new frame, endpoint, event kind, error code or field. File-tool error strings now use `workspace/<project-relative path>` and no longer contain host absolute paths (N54); this is text inside existing `tool.result` errors, not a schema change. `write_gate_status` is still one of `pass` / `advisory` / `fail`; `gates` stays boolean; `write_gate_raw` and limits are unchanged.
- 1.2.1-rc.4.C: no new frame, endpoint, event kind, error code or field. Documentation only: bench JSON `diagnostics.boot_gate_status` / `write_gate_status` are explicitly defined as three-state advisory labels (`pass` / `advisory` / `fail`); `gates` stays boolean-only and no computation or threshold changed.
- 1.2.1-rc.4.B: no new frame, endpoint, event kind, or error code. `tool.fs.list` result additively gains `root:"workspace"`; `path` keeps its existing root-relative meaning (`.` is the root, `sub` is a child), so old clients can ignore `root`. No path-resolution or permission change.
- 1.2.1-rc.4.A: no new frame, endpoint, event kind, or error code. The tool list additively includes `tool.fs.list` (`path` optional; returns `name`/`kind`/`bytes`), which old front ends handle as an ordinary tool. `model.retry` remains the existing event; for an empty-name call its payload additively carries `reason:"empty_tool_name"`, `calls`, `total` and `message`, which old clients can ignore. The third empty-name call ends with `chat.finished(status=failed,error=…)`; no new status value. The `tool.fs.list` result shape is plugin/kernel protocol and reaches the front end as a normal `tool.result`.
- 1.2.1-rc.4.9: no new frame, endpoint, event kind, or error code. `review.warn` keeps its event kind; its payload now additively carries `source`, `kind`, `model` and `retry` (all optional to old clients). The provider plugin stream now carries `text` and optional `warn` in `done`; this is internal kernel/plugin protocol, not a front-end wire field. `review.verdict` fields are unchanged. N43 and N45 are parser/prompt behavior, not wire changes.
- 1.2.1-rc.4.8: no new frame, endpoint, event kind, or error code. `chat.send` now returns `run` (u64) beside `session`, `accepted` and `turn`; `chat.finished.payload` adds `run` (u64). Both are additive. Clients that subscribe to a shared event stream should ignore `chat.finished` whose `run` is not their own; otherwise a force-killed old turn can surface as their `stopped` result. `session.create` may now cancel an old same-session holder owned by another connection before taking over; this is a behavior correction, not a new method.
- 1.2.1-rc.4.7: no new frame, endpoint, event kind, or error code. A `permission_denied` `tool.result` now carries `hint` (string) telling the model not to retry the same tool and to finish in prose; old clients can ignore it. Judge evidence acceptance is semantic only: 6 CJK characters, 3 English words, or 10 ASCII alphanumeric characters; `review.verdict` fields are unchanged. The math-derivation requirement is system-prompt text, not a wire change.
- 1.2.1-rc.5.19: no new frame, endpoint, event kind, error code or field. `plugin.command` still carries the declared `/kb-clear`; `kb-clear`, `kb-list`, `kb-stats`, `kb-remove`, `kb-export` and `kb-import` now skip the embedding preflight, while `kb-add` / `kb-search` keep it. Turning the `tool` plugin off removes non-`kb.*` tool definitions from the prompt; this is internal context construction, not a wire change. `ctx.inspect` / `session.resume` shapes are unchanged.
- 1.2.1-rc.5.18: no new frame, endpoint, event kind, error code or field. The prompt order is internal: only the stable base prompt and tool definitions stay in `system`; per-turn `task_state`, skills, memory and summary cards move into a `[runtime_context]` user message so Ollama can reuse its prompt prefix. `cached_tokens` still comes from native Ollama `prompt_eval_cached_count`, OpenAI-compatible `usage.prompt_tokens_details.cached_tokens`, DeepSeek-compatible hit/miss fields, or llama.cpp/LM Studio `timings.cache_n`; a reported `0` is a real miss (`0.0%`), an absent field is unknown (`null`/`—`). TUI rendering is local, not a wire change. `ctx.inspect` / `session.resume` shapes are unchanged.
- 1.2.1-rc.5.17: no new frame, endpoint, event kind, error code or field. `plugin.settings.kb.cpu_offload` semantics are clarified: `false` now makes the plugin send Ollama native `options.num_gpu:999` (GPU or fail), while `true` keeps `options.num_gpu:0` + `keep_alive:-1`. This is an internal plugin request, not a front-end wire change. `sidebar.json` now merges the current snapshot over the existing disk file, preserves metrics through compaction, and writes `null` when a turn has no provider usage; `ctx.inspect` / `session.resume` shapes are unchanged.
- 1.2.1-rc.5.16: no new frame, endpoint, event kind or error code. `model.done.payload` additively carries an optional `usage` object with `input_tokens`, `output_tokens`, `cached_tokens`, `eval_duration_ns` and `total_duration_ns` (all u64; absent means unknown, not zero). The `ctx.inspect` / `session.resume` `snapshot` additively carries `input_tokens`, `output_tokens`, `cached_tokens`, `cache_hit_pct` (one decimal) and `tok_s_estimated` (bool); `tokens` remains an alias of output tokens. `tok_s` is now derived from provider `eval_count / eval_duration` when available; without it the value is marked estimated and the WebUI adds `≈`. `elapsed_ms` now covers the whole model request, including the thinking phase, but not context assembly, tools or review. `data/sessions/<id>/sidebar.json` mirrors the snapshot and is written after metrics and before `chat.finished`; a missing field is unknown (`null`/`—`), not dropped. OpenAI-compatible provider requests add `stream_options.include_usage`, which is internal plugin protocol, not a front-end wire change.
- 1.2.1-rc.5.15: no new frame, endpoint, event kind or error code. `model.done.payload` additively carries an optional `eval_count` (u64; Ollama `eval_count` or OpenAI-compatible `usage.completion_tokens`); when absent, clients must not infer zero. The `ctx.inspect` / `session.resume` `snapshot` additively carries `tokens`, `elapsed_ms` and `tok_s` (one decimal); old clients can ignore them. The kb `plugin.settings` schema adds the booleans `prefer_search` and `cpu_offload`, keeping the existing schema/values shape. `data/sessions/<id>/sidebar.json` is a local UI cache, not a wire message; it contains the full snapshot plus `persisted_ms`, is overwritten by the kernel after context assembly, turn completion and compaction, and a missing/unreadable file surfaces as “no snapshot yet”.
- 1.2.1-rc.5.14: adds the `plugin.recover` JSON-RPC method (no params). It returns `{ok, killed, probe}` on success, or `{ok:false, killed, probe, error}` when all spawn variants still fail; `killed` is the number of live plugin processes recycled. It is destructive: all plugins, including provider/storage, are terminated, so an in-flight chat may be interrupted. No frame, endpoint, event kind or error code changed. Clients should treat it as an explicit user action with confirmation, not a retry hook.
- 1.2.1-rc.5.13: no frame, endpoint, event kind or error code change. Markdown table rendering is client-side in `app.js` / `app.en.js`; `plugin.command` request/response shapes are unchanged. The `kb` crash hint is derived from existing error text, and an empty `/kb-stats` result is now shown as a possible crash. No wire-format migration is required.
- 1.2.1-rc.5.12: no frame, endpoint, event kind or error code change. `plugin.list.start_failures` keeps its shape but now survives `plugin.enable` rollback and ordinary disable; only a successful spawn clears the entry. The restart hint text gains the desktop action (`serve；桌面端关闭并重新打开 FeatherAgent`), and first-run `serve` prewarms provider/storage before listening. Clients that match the old `重启内核（serve）` substring still match.
- 1.2.1-rc.5.11: no frame, endpoint, event kind or error code change. `plugin.list` additively gains a top-level `start_failures` map (`{name: {at_ms, attempts, error, exit?, stderr?, child_closed, spawn_probe?, job?}}`) that is host-level history, independent of `live[]`. The 60 s dead-spawn-channel fast fail is internal; clients see the usual `start_error` / `start_failure` plus a `重启内核（serve）` hint. Model context default 16,384 and the retrieval-first prompt are internal policy, not wire fields. WebUI multi-file upload uses the existing `file.attach` then `kb-add` calls, one file at a time; no new endpoint.
- 1.2.1-rc.5.10H: no frame, endpoint, event kind or error code change. `plugin.selftest` additively returns `spawn_probe` (string). `plugin.list.live[].start_failure` additively carries `spawn_probe` (string) and `job` (the same `JobStatus` object as `plugin.selftest`). The provider `context_window` → Ollama `num_ctx` mapping is internal kernel/provider behavior, not a front-end field. The spawn-flag fallback is internal; consumers only see the additive probe strings.
- 1.2.1-rc.5.9: no frame, endpoint, event kind or error code change. The model-facing `kb.search` tool no longer declares `top_k`; the kernel strips a model-supplied `top_k` and uses `plugin_settings.kb.top_k`. The plugin result keeps its existing `{query,model,top_k,hits:[…]}` shape. Direct plugin RPC and TUI `kb-search` may still pass `top_k`. Spawn failures now append a `spawn 探测: …` note to `start_error`; `JobStatus.summary()` no longer labels `total_terminated_processes=0` as a handle leak. All additive/observability changes.
- 1.2.1-rc.5.7: no new frame, endpoint, event kind or error code. `plugin.selftest` adds `closed_attempts` (host-lifetime cumulative count of failed post-create attempts whose `Child` was explicitly closed); `plugin.list.live[].start_failure` adds `child_closed:bool`; `JobStatus` adds `pid` (the querying process; Windows only, `null` elsewhere) and the startup/summary text adds cumulative/terminated counts. The `Child` representation and `close_child()` are internal. Old clients can ignore the additive fields.
- 1.2.1-rc.5.6: no new frame, endpoint, event kind or error code. Adds `plugin.selftest`, which returns `{ok,error,exit,stderr,elapsed_ms,manifest,reaped,job,live}`; on failure `ok:false` and `error` are set, while `job` is always present (on non-Windows it is the all-null/default object). `plugin.list.live[]` additively gains `start_failure` (`null` or `{at_ms, attempts, error, exit?, stderr?}`); `start_error` stays a string for old clients. Permanent retryable spawn failures now include a restart-kernel hint in `error`.
- 1.2.1-rc.5.5: no new frame, endpoint, event kind or error code. `plugin.list.live[]` additively gains `start_error` (`null` or `{at_ms, attempts, error}`); `last_exit` keeps its shape and now also survives an automatic restart as host-level history. Per-plugin lifecycle serialization, the four-attempt spawn window and synchronous exit recording are internal. Old clients can ignore both additive fields.
- 1.2.1-rc.5.4: no new frame, endpoint, event kind or error code. `plugin.list.live[]` additively gains `last_exit` (`null` or `{at_ms, code, success}`); old clients can ignore it. Plugin spawn/shutdown, `CREATE_NO_WINDOW`, spawn retries and graceful stdin-EOF stop are internal lifecycle behavior. `kb` export additively gains a flat `app_version`, and import canonicalizes `normalization` to `normalized`; the bundle is plugin data, not a frontend contract.
- 1.2.1-rc.5.3: technical `tool.*` failures (`Crashed`/`Io`/`Timeout`/`NotReady`, and RPC `-32000` messages containing `plugin crashed`/`not ready`/`未就绪`) restart the plugin and retry once; business errors stay `tool.error` and never trigger a restart. Adds the declared `/kb-export` and `/kb-import` commands, still over `plugin.command`; no frame, endpoint, event kind, or error code changed. The `kb` bundle is plugin data, not a frontend contract.
- 1.2.1-rc.5.2: `plugin.enable {enabled:true}` now resolves the runtime spec, starts the plugin process and completes the `initialize` handshake before returning `enabled:true`; a spawn/handshake failure rolls back the registry and returns `ERR_INTERNAL` instead of a false success. Response shape is unchanged. `plugin.disable` remains unregister-only. This is a lifecycle guarantee, not a new frame or endpoint.
- 1.2.1-rc.5.1: `plugin.settings.values` now returns declared defaults for missing/`null` fields; `plugin.command.args` must be a string; `plugin.enable` honors explicit `enabled:false`; `file.attach` accepts optional `session` and returns `rel`/`workspace`; `kb` adds `timeout_secs` (5–600, default 120) and uses a dedicated embedding timeout. All additive; no frame, endpoint, event kind, or error code changed.
- 1.2.1-rc.5: adds `plugin.commands` and `plugin.command` RPCs, the optional `manifest.tui_commands` field, and the plugin-side `tui.command` method; all additive. Adds the built-in `kb` plugin (disabled by default) and `kb.search` tool. `kb.search` is only in the model tool list while `kb` is enabled; its result is `{query,model,top_k,hits:[{path,chunk,score,text}]}`. The index belongs to the plugin (`data/knowledge-base/index.json`), not the kernel. No frame, endpoint, event kind, or error code changed.
- 1.2.1-rc.4.6: no new frame, endpoint, event kind, or error code. `model.message` adds `truncated: bool` (true when the provider finish reason is `length`); old clients can ignore it. `config.get` / `config.set` accept the new `max_output` field (default 2048), which is additive. `review.verdict` is unchanged. `bench --json` is a CLI diagnostic, not a wire method: its `gates` object is now boolean-only, and `platform`, `write_gate_status`, `write_gate_raw`, thresholds and `reliability` moved to `diagnostics`; scripts must migrate their reads.
- 1.2.1-rc.4.5: no new frame, endpoint, event kind, or error code. `review.verdict` keeps its fields; write-file tasks simply produce judge-only rubric items. `bench --json` keeps its shape and adds `write_gate_status` / `write_gate_raw` inside `gates`.
- 1.2.1-rc.4.4: no new frame, endpoint, event kind, or error code. The write-task review now feeds the judge `tool.fs.write` success plus file content inside the existing review payload; bench stop/join and temp-dir cleanup are internal, and `chat_scroll` clamping is TUI-local. `review.verdict` fields (`pass`/`failed`/`items`/`evidence`/`attempts`/`votes`/`artifacts`) are unchanged. `bench --json` shape is unchanged; failures now return explicit `bench:boot_stop` / `bench:rpc_stop` text in `error`.
- 1.2.1-rc.4.3: no new frame, endpoint, event kind, or error code. The review-gate file-content evidence for explicit write tasks is internal engine/plugin input, not a wire payload; `ipc::try_connect` and the cold-spawn measurement fix are internal. All external methods, events and status values are unchanged.
- 1.2.1-rc.4.2: no new frame, endpoint, event kind, or error code. `bench --json` moves `boot_gate_trusted` out of `gates` and into a top-level `advisory_gates` object with `boot_gate_status` and `reliability`; `metrics` keeps the diagnostic field. The context parser also recovers XML-style function/parameter calls, and the Ollama provider can salvage them from accumulated stream text; this is provider-side compatibility, not a wire change. All additive.
- 1.2.1-rc.4.1: no new frame, endpoint, event kind, or error code. Tool results for `web.search|news|fetch` add `audit_artifact` beside `artifact` / `artifact_kind` (the audit file lives under `<data>/web-artifacts/<session>/`); `review.guide` adds `final_artifact` pointing at `<data>/review-artifacts/<session>/<ms>-rubric-final.json`. `review.guide` keeps `artifact` for the accepted attempt. Plain-text `tool_call <name> {...}` in a model answer is a compatibility fallback inside the context parser, not a wire change; standard providers should still send structured `tool_calls`. All additive.
- 1.2.1-rc.4: `file.attach` / `file.prepare` are additive methods on the same HTTP RPC `/rpc` endpoint used by WebUI; request `{path}` or `{name,data_base64}`, response `{path,copied,source,name,bytes}`. Errors use `-32602` with `attachment_not_found|attachment_not_file|attachment_empty|attachment_too_large|attachment_write_failed|attachment_copy_failed|attachment_invalid_base64`. No new frame, endpoint, or event kind. Tool results for `web.search|news|fetch` may add `artifact` / `artifact_kind`; bench JSON adds `boot_gate_raw`, `boot_gate_trusted`, `boot_gate_status`, and `reliability`; `tool.call` adds `attempt` and `call_index`. `must_include` adds `match` / `min_matches`. All additive; prompt text and plugin internals only otherwise.
- 1.2.1-rc.3.6: no new wire message, frame, endpoint, or error code. Bench JSON adds `boot_percentiles_consistent` (P50 ≤ P90 from the same sorted samples) and `gates.metrics_consistent`; both are additive. `review.warn` may now report a fixture item dropped because its `must_not_include` contained `REVIEW-FINAL` / `REVIEW-START` / `<...>` / `__FILL` / `{{` / `}}`. `must_include` is interpreted as whitespace/punctuation-separated terms during hardcheck; prompt text changed, not the wire contract. The English `-en` binaries use the same protocol.
- 1.2.1-rc.3.5: no new wire message, frame, endpoint, or error code. `review.parse_rubric` adds `advisory` (ids of subjective items excluded from hardcheck and judge); `review.warn` may report dropped placeholder/example items (`已丢弃占位符/示例判据 …`) and subjective downgrades. `must_include` accepts a string array and hardcheck requires every phrase. A rubric with no executable criterion after retries now fails `review_prepare` instead of proceeding. `GUIDE_SYSTEM` placeholder tokens changed to `__FILL_*__`; this affects prompt text only, not the wire contract.
- 1.2.1-rc.3.4: no new wire message, frame, endpoint, or error code. `review.guide` payload adds `artifact` (path or empty string when writing failed). `review.verdict` adds `attempts` (judge model calls), `votes` (completed votes, 2 when the third is skipped by early stop) and `artifacts` (judge artifact paths). Guide and judge rollouts are written under `<data>/review-artifacts/<session>/` before parsing; this is best-effort and never fails the gate. Rubric parsing now also receives the user input, so `criterion` / `check` / `must_include` / `must_not_include` placeholders and `REVIEW-FINAL` / `REVIEW-START` tokens absent from the task are rejected. No setting field changed.
- 1.2.1-rc.3.3: no new wire message or field. `review.hardcheck` / `review.judge` are plugin-internal: hard/negative/count/glob/regex criteria are settled by hardcheck, only description items reach the judge, and the judge evidence rule is unchanged for those items. `review.warn` text changes for soft `min_points` (“按软判据接受…”) and for unevaluated description items. `plugins/review-gate/plugin.json` declares five additional settings (routing, pattern engine, votes, aggregation, early stop) relayed by `plugin.settings`; `judge.votes` accepts only 1 or 3. Bench JSON adds `boot_ms_p90`, `boot_sample_count`, `env.reliability` and an optional `env.note`. No frame, endpoint, or error code changed.
- 1.2.1-rc.3.2: no new message or field. `review.hardcheck` (plugin-internal, not wire) now returns a `soft` array for `min_points` shortfalls; the engine emits `review.warn` (`text` starts with “min_points 机器计数不足，交 judge 复核”) and appends a machine-count note to the judge input, so the judge decides from the answer instead of a hard rejection. `review.feedback.text` now labels failed items `〔1〕`/`〔2〕` instead of bare `c1:` prefixes; the event payload (`round`/`failed`/`text`/`next_temperature`) is unchanged.
- 1.2.1-rc.3.1: `review.guide` (25), `review.verdict` (26), `review.finished` (27), `review.feedback` (28) are joined by `review.warn` (29, payload `{text, model, attempts, retry?}`). A warn means “evaluated with a weaker rubric” or “this attempt was rejected and retried”, never “the gate failed”; a rubric with description-only items is evaluated judge-only and warned, while a guide that cannot produce any criterion still ends in `degraded`. `review.guide` payload `attempts` tells which attempt produced the rubric; `review.guide` plugin call accepts an optional `feedback` argument carrying the previous validation error.
- 1.2.1-rc.2.1: when review-gate is enabled and the turn completes, `chat.finished.status` is `ok` (approved), `unapproved` (round limit reached without approval), or `degraded` (guide/judge failed twice). The payload `review.status` mirrors `approved|unapproved|degraded`; `review.verdict.items[]` carries `criterion` and `check` in addition to `evidence`. Clients must not assume `ok` means reviewed-and-approved.

- `chat.inject` writes `user.message` (`source:"steer"`, `during_turn:true`) then interrupts generation; an idle session returns a business error, so use `chat.send`.
- Compaction writes `context.compacted` (code 24) with `summary` / `covers_until_seq` / `compacted_events` / `before_chars` / `after_chars`; the model view keeps only events after the cutoff, while raw text remains in the append-only log.
- `web.search` / `web.fetch` / `web.news` / `web.suggest` / `web.status` are absent when `search_provider=none`; `local` needs no key, `deepseek` does. Web results are always `untrusted:true`. Local search is keyless; DeepSeek billing is in `docs/v1.2.0-rc.1-Changes.md` §2.
- `web.search` / `web.news` `count` is declared `integer`; when a small model sends a numeric string (e.g. `"5"`), the kernel normalizes it to an integer before forwarding and preserves the original `tool.call` params. Clients must not depend on the string type.
