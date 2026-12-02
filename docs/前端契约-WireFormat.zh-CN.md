# FeatherAgent 前端契约 · Wire Format v1.0

> 适用版本：FeatherAgent **ov1.2.1-V**（内嵌 `1.2.1-rc.5.19`；契约 API `1.0`）
> 本文描述**真正在线上传输的字节**，不是设计草案。任何第三方前端（Python / Node / Go / C# / WebSocket 桥）都应按本文实现，不要再靠试错猜测分帧。

## 1. 传输端点

| 平台 | 端点 | 说明 |
|---|---|---|
| Windows | 命名管道 `\\.\pipe\featheragent-<hash>` | 默认 DACL 同用户可访问；`PIPE_REJECT_REMOTE_CLIENTS` |
| Linux / macOS | Unix domain socket `<root>/runtime/ipc/featheragent.sock` | 权限 `0600` |

服务端启动成功后会把**实际端点**写入：

```
<root>/runtime/ipc/endpoint
```

内容示例：

- Windows：`\\.\pipe\featheragent-a49fcfef058c3da5`
- Unix：`/home/user/fa/runtime/ipc/featheragent.sock`

第三方前端应优先读这个文件，不要自己复刻 `blake3` 管道名派生规则。

启动期还有两个状态文件：

```
<root>/runtime/ipc/starting   # serve 已开始初始化，JSON 含 pid/version/started_at_unix_ms
<root>/runtime/ipc/ready      # 已成功绑定端点，可连接；JSON 含 endpoint/pid/version
```

`starting` 存在而 `ready` 不存在 = 内核启动中，不是通道故障。`chat` 会等待最多 5 s 并输出“内核未就绪（启动中，约 Ns）”；第三方前端也应这样提示，不要直接报 `ENOENT`。启动失败/退出时 `starting`、`ready`、`endpoint` 会被清理。

## 2. 分帧：4 字节小端长度 + 消息体

**每一帧**（请求、响应、事件通知都一样）：

```
+----------------+--------------------------------+
| u32 LE length  | body (length bytes)            |
+----------------+--------------------------------+
```

- `length` 是**消息体字节数**，不含这 4 字节帧头。
- 上限 **64 MiB**（67,108,864 B）。超过即断连，错误 `frame too large`。
- 没有 newline 分隔，没有 `Content-Length:` LSP 头，没有 u32-BE。
  报告里用这四种方式探测全部失败，是因为分帧/编码都不匹配，不是服务端“没响应”。

### 2.1 消息体编码

由服务端启动参数决定，**整个连接生命周期内固定**：

```bash
featheragent serve --codec msgpack   # 默认
featheragent serve --codec json      # 调试/第三方参考客户端
```

| codec | body 编码 | 典型首字节 |
|---|---|---|
| `msgpack`（默认） | MessagePack **named map**（字段名做 key，不是数组） | `0x83` / `0x84` 等 `fixmap` |
| `json` | UTF-8 JSON 对象 | `0x7b`（`{`） |

> 关键：**响应使用什么编码，由服务端 `--codec` 决定；客户端必须用同一种编码发请求，并按同一种编码解响应。**
> v1.1.1 的 bug 是 `--codec json` 只影响读、写仍硬编码 MsgPack；1.1.2 已修复，`initialize.result.codec` 会如实返回 `json` 或 `msgpack`。

`initialize` 返回示例（JSON codec）：

```json
{"jsonrpc":"2.0","id":1,"result":{
  "version":"1.2.1-rc.4.11","contract":"1.0","transport":"pipe",
  "codec":"json",
  "paths":{"install_root":"...","data":"...","workspace":"...","runtime":"..."}
}}
```

## 3. JSON-RPC 2.0 信封

请求：

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}
```

成功响应：

```json
{"jsonrpc":"2.0","id":1,"result":{...}}
```

错误响应：

```json
{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"..."}}
```

事件通知（无 `id`，服务端主动推送）：

```json
{"jsonrpc":"2.0","method":"event","params":{
  "kind":"model.delta","payload":{"session":"cli","text":"...","first":true},
  "seq":4,"ts":1795331532077826435
}}
```

- `seq` 是连接内事件序号，单调递增。
- `ts` 是 Unix 纳秒时间戳（整数）。

## 4. 握手顺序（必须按这个来）

1. 连接端点。
2. 发 `initialize`，等响应；建议客户端 3 秒超时。
   - 超时通常表示内核未启动、端点文件过期，或 codec 不匹配导致服务端解帧失败。
3. 发 `session.create`（`params.session` 可省略，默认 `cli`）。
4. 发 `event.subscribe`（可选 `kinds` 数组；不传表示全部）。
5. 发 `chat.send`（`params.text` 必填，`params.session` 与第 3 步一致）。
6. 循环读帧，处理 `method == "event"` 的通知，直到 `params.kind == "chat.finished"` **且** `payload.run` 等于本次 `chat.send` 返回的 `run`；不要把其他 run 的 finish 当成自己的结果。

### 4.1 最小 Python 片段（JSON codec）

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

Windows 命名管道在 Python 里可用 `open(r'\\.\pipe\featheragent-...', 'r+b', buffering=0)`；读写同样是「4 字节小端长度 + body」，但**不要**用 `readline()`。

## 5. 方法集（契约 1.0）

| 方法 | 作用 | 关键参数 |
|---|---|---|
| `initialize` | 握手、返回版本/路径/实际 codec | 无 |
| `system.info` | 内核状态、告警、门禁 | 无 |
| `session.create` | 创建/复用会话 | `session`（可选）、`workspace`（项目名，可选） |
| `session.list` | 列出会话 | 无 |
| `session.resume` | 恢复已有会话 | `session` |
| `session.fork` | 从某会话分叉 | `session`、`as`、`from_seq` 等 |
| `event.subscribe` | 订阅事件 | `kinds`（可选字符串数组） |
| `chat.send` | 发送用户消息，流式返回事件 | `text` 必填、`session` |
| `chat.stop` / `chat.cancel` | 紧急停止并保留上下文 / 兼容别名 | `session` |
| `chat.inject` | 运行中插入引导（打断后继续） | `session`、`text` |
| `tool.confirm` / `tool.deny` | 确认/拒绝待执行工具 | `token`（来自 `tool.confirm_request`）、`allow` |
| `ctx.inspect` | 查看上下文组装细节 | 见实现 |
| `context.compact` | 手动压缩旧回合为检查点 | `session` |
| `workspace.list` / `workspace.create` | 列出/创建项目工作区 | `name`（仅 create） |
| `search.status` | 联网搜索配置状态（不验证 key 有效性） | 无 |
| `config.get` / `config.set` / `config.replace` | 读取/修改运行配置 | `config.get`：无参数返回完整配置；`path` 支持 `temperature` 或 `/temperature`，返回 `{value, config}`。`config.set`：`{patch}` 或 `{path,value}`。`config.replace`：`{config}` 整份替换 |
| `provider.models` | 读取 provider 的模型列表 | `provider`、`base_url`、`model`（均可选） |
| `storage.stats` / `storage.gc` | 存储统计/回收 | 无 |
| `plugin.list` | 插件清单 | 无 |
| `plugin.enable` / `plugin.disable` | 启停插件 | `name` |
| `plugin.settings` | 读取插件自述的设置 schema 与当前值 | `name` |
| `plugin.commands` | 列出已启用插件声明的 TUI 命令 | 无 |
| `plugin.command` | 把 TUI 斜杠命令转述给声明它的插件 | `command`、`args`（字符串），可选 `plugin`、`session`/`workspace` |
| `plugin.selftest` | 启动临时探针、完成 `initialize`、立即终止，并返回 spawn/Job 诊断 | 无 |
| `plugin.recover` | 回收全部插件进程、清空死 spawn 通道熔断并重新探测 Windows spawn 通道，不必重启内核（增量，rc.5.14） | 无 |
| `file.attach` / `file.prepare` | 上传或解析本地附件，返回模型应使用的路径 | `path`，或 `name` + `data_base64` |
| `plugin.install` | 安装插件 | `path`（含 `plugin.json` 的目录绝对路径） |

完整参数以 `src/server/mod.rs` 的 `dispatch` 为准；本文只锁定**传输层**，避免第三方再被分帧卡住。工具调用没有独立 RPC：模型/会话通过 `chat.send` 触发，工具结果以事件形式回传。`model.message` 的 `finish` 可能是 `tool_calls`，随后依次出现 `tool.call` / `tool.result`。业务错误（路径越界/缺参数/文件不存在）为 `tool.error`；只有插件崩溃/超时/IO 故障才为 `tool.failed`；这类故障会先重启插件并重试一次，重试仍失败才发终态 `tool.failed`；连续 3 次技术失败会为该工具发 `tool.degraded`。provider 必须把结构化 tool_calls 放进 `done` 事件，而不是只拼接文本。
> **消费方须知（N56）：** `tool.result` 只表示“调用执行完成并返回了值”——成功，或 `denied:true` 的结构化拒绝；失败不会以 `tool.result` 出现：业务失败是 `tool.error`（路径越界、缺参数、文件不存在），技术失败是 `tool.failed`（插件崩溃、超时、IO；内核会先重启并重试一次，重试仍失败才是终态）。只渲染 `tool.result` 的前端会静默漏掉这些失败，三类都要订阅；只有 `tool.call` 而没有任何终态事件时，应视为仍在执行。


### 5.1 工具确认与拒绝（v1.1.4）

- dangerous 工具需要确认时，内核广播 **notification** `tool.confirm_request`，参数为 `session` / `token` / `tool` / `risk`，并在 v1.2.1-rc.3.1 增加 `arguments`（模型产出的原始 JSON）与 `preview`（人读文本：`tool.shell` 给 `$ <命令>` 加其余参数，其他工具给缩进 JSON，超 4 KB 截断）。前端应展示 `preview`，且必须容忍它缺失（老内核）。
- 前端用 `tool.confirm`（`{"token":"...","allow":true}`）或 `tool.deny`（`{"token":"..."}`）响应。
- 拒绝时除 `permission.denied` 外，还会写入一条结构化 `tool.result`：`{"denied":true,"result":{"error":"permission_denied","reason":"user_denied|确认超时","tool":"..."}}`，模型下一轮可据此解释。
- `chat` 命令支持 `--allow <tool,...>` / `--yes` 自动确认；未放行时默认立即 deny（`--confirm-timeout` 可保留人工窗口）。
- 空响应自动重试一次时写入 `model.retry` 事件（`attempt` / `reason` / `temperature`）；仍失败则 `chat.finished status=failed`。

### 5.2 设置与模型发现（v1.1.7）

前端设置页统一走以下链路，不要直接改 `config.json`：

```json
// 1) 读取
{"method":"config.get","params":{}}
// → {"provider_plugin":"provider-ollama","base_url":"...","model":"qwen3.5:4b",
//    "temperature":0.7,"context_window":8192,"max_turns":6,"auto_allow_safe":true,
//    "workspace_root":"",...}

// 2) 发现模型（Ollama 读 /api/tags；OpenAI 兼容读 /v1/models）
{"method":"provider.models","params":{"provider":"provider-ollama","base_url":"http://127.0.0.1:11434","model":"qwen3.5:4b"}}
// → {"provider":"provider-ollama","models":["qwen3.5:4b","..."],"probe":{...}}
// models 已去重；失败时仍返回 200：{"provider":"...","models":[],"error":"..."}，前端应允许手填模型

// 3a) 保存单个字段（原子读-改-写，推荐脚本/多前端）
{"method":"config.set","params":{"path":"temperature","value":0.6}}
// → {"config":{...完整新配置...}}

// 3b) 保存多个字段（只提交需要改的字段；WebUI/TUI 使用）
{"method":"config.set","params":{"patch":{
  "provider_plugin":"provider-ollama","model":"qwen3.5:4b","temperature":0.6,
  "context_window":8192,"max_turns":6,"auto_allow_safe":true
}}}
// → {"config":{...完整新配置...}}

// 3c) 整份替换（迁移/导入）
{"method":"config.replace","params":{"config":{...完整 Config...}}}
```

- `config.set` / `config.replace` 都在内核配置锁内完成“读 → 改 → 校验 → 临时文件 + 原子替换 → 更新内存 → 发 `config.changed`”，因此两个前端并发保存不会后写覆盖前写；`config.set` 的 `path` 支持 `temperature` 或 `/temperature`，未知字段返回 `-32602`。
- `config.replace` 才表示整份替换；不要把 `config.set` 的 patch 当作 replace。
- 温度范围 0.0–2.0；`context_window` 512–131072；`max_turns` 1–32；`provider_plugin` 必须是已登记插件，否则服务端返回 `-32602`。
- 空响应重试仍固定 `temperature=0.7`，与用户设置无关。
- `workspace_root` 为空表示 `<安装根>/workspace`；相对路径按安装根解析，绝对路径可指向安装目录外。它是**项目容器**，不是某个会话的沙箱：容器下一层 `<workspace_root>/<project>/` 才是工作区。它是**启动期配置**：`config.set` 会持久化并立即返回新配置，但运行中的内核不热迁移工作区，需重启 `serve`。
- 每个项目工作区各自拥有 `<workspace_root>/<project>/.featheagent/{worklog.md,memory.md,README.md}`（不覆盖已有内容）。内核自动追加 worklog（真实 UTC 时间、目标、工具、状态），模型不手写时间；容器根不再创建 `.featheagent`。
- 会话创建时可传 `workspace` 绑定项目；旧日志无 workspace 时回落 `default`。工具路径 `workspace/xxx` 与 `xxx` 都落在当前项目根。
- `ctx.inspect` 是诊断接口，不保证拿到会话锁：锁繁忙时返回 `state:"busy"`、`snapshot:null`，前端不要据此判定回合失败。

### 5.3 插件管理（v1.1.7）

插件管理完全走 RPC，不直接改 `data/plugins/registry.json`：

```json
// 列表：registry 是登记表，live 是当前运行状态
{"method":"plugin.list","params":{}}
// → {"registry":[{"name":"tool","program":"...","args":[],"category":"tool",
//                 "enabled":true,"blake3":"..."}],
//    "start_failures":{"kb":{"at_ms":...,"attempts":1,"error":"...","child_closed":false,...}},
//    "live":[{"name":"tool","state":"ready|stopped","manifest":{...}}]}

// 安装：path 是含 plugin.json 的目录绝对路径
{"method":"plugin.install","params":{"path":"D:\\plugins\\my-tool"}}
// → {"installed":{"name":"my-tool","program":"...","enabled":true,...}}

// 启停：同步 registry 与运行进程
{"method":"plugin.enable","params":{"name":"my-tool"}}
{"method":"plugin.disable","params":{"name":"my-tool"}}

// 设置：插件自述 schema，内核原样转述
{"method":"plugin.settings","params":{"name":"review-gate"}}
// → {"name":"review-gate","root":"review_gate","title":"...","description":"...",
//    "fields":[{"key":"max_rounds","label":"最大修订轮次","type":"int",
//               "default":2,"min":1,"max":5,"step":1}, ...],
//    "values":{"enabled":false,"max_rounds":3,...},
//    "defaults":{...}}
```

- `plugin.install` 成功且插件启用时，会立即把 spec 注册进运行 host；`plugin.enable` 重新登记，按需拉起；`plugin.disable` 会终止已运行进程。
- `plugin.list` 的 `registry` 可用于生成动态侧栏；`live.state` 为 `ready` 表示已运行，`stopped` 表示按需启动。
- `plugin.list.start_failures` 是宿主级映射 `{插件名: PluginStartFailure}`，插件被停用/移除后仍保留，与 `live[].start_failure` 不同；前端可据此解释“插件已不在 live[] 里但之前启动失败”。
- 插件 manifest 的 `api` 必须落在契约 `>=1.0 <2.0`；不满足时安装失败。
- `manifest.settings`（可选，v1.2.1-rc.3）是插件设置界面的唯一来源：
  - `root`——这批字段落在哪个配置路径（缺省 `plugin_settings.<插件名>`）；
  - `title` / `description`——表单上方显示什么；
  - `fields[]`——`key`、可选绝对 `path`（用于指向既有顶层键）、`label`、`type`（只允许 `bool|int|number|string|enum`）、`default`、`description`、`placeholder`、`min`、`max`、`step`、`options`、`options_source`（`""` 或 `"models"`）、`allow_custom`、`secret`。
  - `options_source:"models"` 不代表内核解析列表：内核只转述声明，前端自己调既有 `provider.models` RPC 并渲染选择器；`allow_custom:true` 表示列表外的值仍必须能保存（服务没报的模型名要能手动填）。
- 未声明设置项的插件仍会出现在 `plugin.list`；`plugin.settings` 对它返回业务错误（“插件 X 未声明设置项”），前端应回退到清单摘要 + 启用开关。
- 写入走 `config.set`，路径为展开后的 `<root>.<key>`；内核校验类型/区间/枚举，并拒绝 `plugin_settings.<name>` 下未声明的键；首次写声明路径会自动补父级。前端不得硬编码任何插件的字段名，一律按 `plugin.settings` 渲染。
- `registry[]` 条目自带 `settings`（同一份 schema），因此侧边栏可以在插件进程启动前就建好。
- `manifest.tui_commands`（可选，v1.2.1-rc.5）声明额外 TUI 斜杠命令：`name`（不带 `/`，只允许 ASCII 字母数字与 `-`/`_`）、`usage`、`description`。安装/扫描时内核会清洗并去重，随 `registry[]` 持久化。TUI 通过 `plugin.commands` 获取**已启用**插件的命令；固定命令未命中时，它把整条斜杠命令交给 `plugin.command`，内核找到唯一声明者、按需拉起进程，并调用插件方法 `tui.command`，参数为 `{command,args,workspace,data,install_root,settings}`。插件返回 `{text?,...}`，`result.text` 原样显示。`args` 只能是字符串；数组/对象返回 `-32602`，不会被静默转成空串。内置固定命令优先；多个插件声明同名命令时必须用 `plugin` 指定，否则拒绝执行；未声明的命令不会被转发。

示例：

```json
{"method":"plugin.commands","params":{}}
// → {"commands":[{"plugin":"kb","name":"kb-add","usage":"/kb-add <路径>","description":"..."}]}

{"method":"plugin.command","params":{"command":"kb-list","session":"s1"}}
// → {"ok":true,"plugin":"kb","command":"kb-list","result":{"text":"...","files":[...]}}
```

### 5.4 工具错误事件

| kind | 语义 | 是否计入熔断 | 前端建议 |
|---|---|---|---|
| `tool.result` | 工具成功返回，或权限拒绝的结构化结果（`denied=true`） | 否 | 展示结果；拒绝标红 |
| `tool.error` | 工具业务错误（路径越界/缺参数/文件不存在） | **否** | 展示“业务错误”，模型会收到 tool 消息 |
| `tool.failed` | 插件崩溃/超时/IO 故障 | 是（按工具名） | 展示“插件失败”；连续 3 次后显示熔断 |
| `tool.degraded` | 某个工具连续 3 次技术失败被熔断 | — | 该工具从后续 tools schema 移除，system 注入“不要输出 tool_call 语法” |

## 6. 错误码

| code | 含义 |
|---|---|
| `-32601` | 方法不存在 |
| `-32602` | 参数非法 |
| `-32603` | 内核内部错误 |
| `40301` | 观察者只读，禁止写操作 |
| `40401` | 会话不存在 |
| `42901` | 预算/配额超限 |
| `50201` | 插件调用失败 |
| `40901` | 资源被占用（如单客户端能力被占） |

## 7. 多客户端与断连语义（1.1.2 起；1.1.3 补取消，1.1.4 补确认，1.1.5 补设置，1.1.7 补插件/工作区，1.1.8 补停止/引导/压缩/联网）

- Windows 命名管道使用 **overlapped I/O + 每连接独立句柄**，读写互不阻塞。
- `accept` 遇到客户端连上后立即断开（`ERROR_NO_DATA`）会复位实例并返回错误，由 `Server::run` 继续 `accept`；不会永久占死实例。
- 客户端读线程看到 `ERROR_BROKEN_PIPE` / `ERROR_PIPE_NOT_CONNECTED` 按 EOF 处理。
- WebUI / TUI / 第三方客户端可以并发连接；事件总线按连接独立推送。
- 单客户端写操作（如某些治理动作）仍可能返回 `40901`，这是契约语义，不是管道死锁。
- 1.1.3 起，连接断开时若会话正处于 `Assembling` / `Generating` / `ToolExecuting`，内核会取消当前请求、发 `tool.cancelled`（`reason=client_disconnect`）并释放会话 holder；`Cancelled` / `Failed` 状态允许下一次 `chat.send` 重新进入。

## 8. 兼容性边界

- `--codec json` 是**调试/参考实现**能力；WebUI 与 TUI 内置客户端固定使用 MsgPack，默认 `serve` 即可。
- 第三方若选 JSON，必须让服务端也用 `--codec json`，并在 `initialize.result.codec` 校验一致；不一致时不要继续发请求。
- 帧头/上限/方法集属于契约 `1.0`；新增方法只增不改，破坏性变更才升 `CONTRACT_API`。


### 5.4 项目工作区、停止/引导、压缩与联网（v1.1.8）

```json
// 项目容器：root 是容器，workspaces 是容器下一层项目
{"method":"workspace.list","params":{}}
// → {"root":".../workspace","workspaces":[{"name":"default","path":".../default",
//    "has_agent":true,"has_hidden":false}]}

{"method":"workspace.create","params":{"name":"proj-a"}}
// → {"ok":true,"name":"proj-a","path":".../workspace/proj-a","workspaces":[...]}

// 会话绑定项目
{"method":"session.create","params":{"session":"s1","workspace":"proj-a"}}
// → {"session":"s1","workspace":"proj-a"}

// 紧急停止：保留已生成文本；status=stopped（chat.cancel 兼容返回 cancelled）
{"method":"chat.stop","params":{"session":"s1"}}
// → {"ok":true,"preserve_context":true}

// 回合内引导：仅在运行中可用
{"method":"chat.inject","params":{"session":"s1","text":"先别改代码，先列计划"}}
// → {"ok":true,"during_turn":true}

// 手动压缩：至少两个 ChatFinished；保留最后两个完整回合
{"method":"context.compact","params":{"session":"s1"}}
// → {"ok":true,"summary":"...","covers_until_seq":42,"compacted_events":30,
//    "before_chars":9000,"after_chars":600}

// 联网搜索配置状态（configured 只表示环境变量非空）
{"method":"search.status","params":{}}
// → {"provider":"deepseek","base_url":"https://api.deepseek.com",
//    "key_env":"DEEPSEEK_API_KEY","configured":false,"count":5,
//    "billing":"Search/Fetch 按成功请求计费，5 元/1000 次"}
```

### 5.5 文件附件（v1.2.1-rc.4）

`file.attach` / `file.prepare` 由同一个 `src/server/mod.rs` 处理器分发。WebUI 走 HTTP RPC（`POST /rpc`，JSON），因为 WebSocket 单帧上限仍是 1 MiB；TUI 走普通 MsgPack 连接。接受 `path`（本地文件，canonicalize）或 `name` + `data_base64`（浏览器上传）；空对象非法。

```json
{"method":"file.attach","params":{"name":"note.txt","data_base64":"aGVsbG8="}}
// → {"path":".../workspace/default/uploads/...-note.txt","copied":true,
//    "source":"upload","name":"note.txt","bytes":5}
```

安装目录内的本地文件返回 `copied:false` 和 canonical 路径；目录外文件复制到默认工作区。浏览器字节总是落到默认工作区。模型只拿 `result.path`，不拿浏览器路径或目录外原路径。

- `chat.finished.status` 新增 `stopped`；旧客户端应把 `stopped` 与 `cancelled` 都视为“被用户停止”。部分输出以 `model.message(finish=interrupted)` 保留。
- 1.2.1-rc.4.11：wire 无变化。条件性 `model.retry(reason:"blocked_fallback")` 也覆盖“本回合已因工具格式重试过、随后以不同措辞错误（如 `finish=length`）收场、且存在被拒工具”的回合。事件结构与字段不变，`error` 仍放终态 provider 信息；`chat.finished` 以 `ok` 返回并带文字 `model.message`。没有受阻工具的回合仍报 `failed`。
- 1.2.1-rc.4.10H：wire 无变化。`model.retry(reason:"blocked_fallback")` 现在也会在“回合已有被拒/失败的工具调用、随后以工具格式错误（provider `error` 帧）收场”时发出；事件结构不变，provider 的错误信息放在 `error`。`chat.finished` 由 `failed` 变为 `ok`，并带一条文字 `model.message`。没有受阻工具、只有畸形调用的回合仍判 `failed`。
- 1.2.1-rc.4.F：wire 无变化。`model.retry(reason:"blocked_fallback")` 是**条件性**事件：只有“本回合有被拒/失败的工具调用，且最终既无正文也无工具调用”时才会发出；模型自己用文字回答时不会出现。内核代写的 `无法完成这次访问：…` 同理。消费方不得把“没有 `blocked_fallback`”当成失败。
- 1.2.1-rc.4.E：没有新增帧、端点、事件类型、错误码或字段。`model.retry` 结构不变，只在“一整轮工具全被拒/失败、否则会零答复”时新增原因值 `blocked_fallback`，随后内核发一条带文字说明的 `model.message` 并以 `ok` 收尾。`permission_denied` 的 hint 文本有调整，路径越界统一返回 `路径越界：不允许访问项目工作区外的路径`；两者都是既有字符串字段。`tool.result` / `tool.error` / `tool.failed` 的语义未变，并按上文补了说明（N56）。
- 1.2.1-rc.4.D：没有新增帧、端点、事件类型、错误码或字段。文件工具的错误文本改用 `workspace/<项目相对路径>`，不再包含宿主机绝对路径（N54）；这是既有 `tool.result` 错误文本，不是 schema 变化。`write_gate_status` 仍是 `pass` / `advisory` / `fail` 三选一；`gates` 仍只含布尔；`write_gate_raw` 与阈值未改。
- 1.2.1-rc.4.C：没有新增帧、端点、事件类型、错误码或字段。仅补文档：bench JSON 的 `diagnostics.boot_gate_status` / `write_gate_status` 明确为三态建议标签（`pass` / `advisory` / `fail`）；`gates` 仍只含布尔，计算与阈值未改。
- 1.2.1-rc.4.B：没有新增帧、端点、事件类型或错误码。`tool.fs.list` 的结果增量增加 `root:"workspace"`；`path` 保持既有根相对语义（`.` 是根，`sub` 是子目录），旧客户端可忽略 `root`。路径解析与权限不变。
- 1.2.1-rc.4.A：没有新增帧、端点、事件类型或错误码。工具清单增量加入 `tool.fs.list`（`path` 可选，返回 `name`/`kind`/`bytes`），旧前端无需特殊处理。`model.retry` 仍是既有事件；空名调用时 payload 增量携带 `reason:"empty_tool_name"`、`calls`、`total`、`message`，旧客户端可忽略。`chat.finished(status=failed,error=…)` 用于第 3 次空名熔断，状态值本身不变。`tool.fs.list` 的返回结构是插件/内核协议，前端只把它当普通 `tool.result`。
- 1.2.1-rc.4.9：没有新增帧、端点、事件类型或错误码。`review.warn` 仍是既有事件，payload 增量携带 `source`、`kind`、`model`、`retry`（旧客户端可忽略）。provider 插件的流式 `done` 现在带完整 `text` 与可选 `warn`；这是内核与内置插件之间的协议，不是前端 wire 字段。`review.verdict` 字段不变；N43 与 N45 是解析/提示词行为，不是 wire 变更。
- 1.2.1-rc.4.8：没有新增帧、端点、事件类型或错误码。`chat.send` 返回值在 `session`、`accepted`、`turn` 之外新增 `run`（u64）；`chat.finished.payload` 新增 `run`（u64），都是增量。订阅共享事件流的客户端应忽略 `run` 不是自己那次 `chat.send` 的 `chat.finished`；否则被强杀的旧回合可能被当成自己的 `stopped` 结果。`session.create` 现在可能先取消同会话旧 holder（属于其他连接）再接管；这是行为修正，不是新方法。
- 1.2.1-rc.4.7：没有新增帧、端点、事件类型或错误码。`permission_denied` 的 `tool.result` 新增 `hint` 字符串，提示模型不要重复调用同一工具、改用文字完成；旧客户端可忽略。judge evidence 的接受条件只是语义调整（6 个汉字 / 3 个英文词 / 10 个 ASCII 字母数字字符），`review.verdict` 字段不变。数学推导要求是系统提示文本，不是 wire 变更。
- 1.2.1-rc.5.19：没有新增帧、端点、事件类型、错误码或字段。`plugin.command` 仍承载已声明的 `/kb-clear`；`kb-clear`、`kb-list`、`kb-stats`、`kb-remove`、`kb-export`、`kb-import` 现在跳过 embedding 预检，`kb-add` / `kb-search` 保留预检。关闭 `tool` 插件会把非 `kb.*` 工具定义从提示词移除，这属于内部上下文构造，不是 wire 变更。`ctx.inspect` / `session.resume` 结构不变。
- 1.2.1-rc.5.18：没有新增帧、端点、事件类型、错误码或字段。提示词顺序属于内部实现：只有稳定的基础提示词与工具定义留在 `system`，每轮 `task_state`、技能、记忆与摘要卡移入 `[runtime_context]` user 消息，让 Ollama 能复用提示词前缀。`cached_tokens` 仍来自 Ollama 原生 `prompt_eval_cached_count`、OpenAI 兼容 `usage.prompt_tokens_details.cached_tokens`、DeepSeek 兼容 hit/miss 字段，或 llama.cpp/LM Studio `timings.cache_n`；明确返回 `0` 是真实未命中（`0.0%`），字段缺失才是未知（`null`/`—`）。TUI 渲染属于本地显示，不是 wire 变更。`ctx.inspect` / `session.resume` 结构不变。
- 1.2.1-rc.5.17：没有新增帧、端点、事件类型、错误码或字段。`plugin.settings.kb.cpu_offload` 语义收紧：`false` 时插件向 Ollama 原生 `/api/embed` 发送 `options.num_gpu:999`（全量上 GPU，显存不足直接失败）；`true` 时仍发送 `options.num_gpu:0` + `keep_alive:-1`。这是插件内部请求，不是前端 wire 变更。`sidebar.json` 改为把当前快照合并到磁盘旧文件上，压缩时保留指标；某轮 provider 没有回传用量时写入 `null`；`ctx.inspect` / `session.resume` 的结构不变。
- 1.2.1-rc.5.16：没有新增帧、端点、事件类型或错误码。`model.done.payload` 增量携带可选 `usage` 对象：`input_tokens`、`output_tokens`、`cached_tokens`、`eval_duration_ns`、`total_duration_ns`（均为 u64；缺失表示未知，不是 0）。`ctx.inspect` / `session.resume` 的 `snapshot` 增量携带 `input_tokens`、`output_tokens`、`cached_tokens`、`cache_hit_pct`（一位小数）与 `tok_s_estimated`（布尔）；`tokens` 仍是输出 token 的别名。provider 提供 `eval_count / eval_duration` 时 `tok_s` 按它计算；没有时标记为估算，WebUI 显示 `≈`。`elapsed_ms` 改为整轮模型请求墙钟，包含思考阶段，但不含上下文组装、工具执行与 review。`data/sessions/<id>/sidebar.json` 与 snapshot 一致，在 metrics 写入后、`chat.finished` 之前落盘；字段缺失表示未知（`null`/`—`），不是被丢掉。OpenAI 兼容 provider 请求新增 `stream_options.include_usage`，属于插件内部协议，不是前端 wire 变更。
- 1.2.1-rc.5.15：没有新增帧、端点、事件类型或错误码。`model.done.payload` 增量增加可选 `eval_count`（u64，Ollama 的 `eval_count` 或 OpenAI 兼容的 `usage.completion_tokens`）；不返回时前端不得推断为 0。`ctx.inspect` / `session.resume` 的 `snapshot` 增量增加 `tokens`、`elapsed_ms`、`tok_s`（保留一位小数），旧客户端可忽略。`plugin.settings` 的 kb 声明新增 `prefer_search` 与 `cpu_offload` 两个布尔项，仍走既有 schema/values 形状。每个会话的 `data/sessions/<id>/sidebar.json` 是本地 UI 缓存，不是 wire 消息；文件包含完整 snapshot 与 `persisted_ms`，由内核在上下文组装、回合结束和压缩后覆盖写入，读取失败时前端显示“尚无快照”。
- 1.2.1-rc.5.14：新增 `plugin.recover` JSON-RPC 方法（无参数）。成功返回 `{ok, killed, probe}`；三种 spawn 变体仍全失败时返回 `{ok:false, killed, probe, error}`；`killed` 为回收的存活插件进程数。它是破坏性动作：会终止所有插件（含 provider/storage），正在生成的回答可能中断。帧、端点、事件类型与错误码均未变化；前端应把它作为带确认的显式用户动作，而不是自动重试钩子。
- 1.2.1-rc.5.13：帧、端点、事件类型与错误码均未变化。Markdown 表格渲染在 `app.js` / `app.en.js` 客户端完成；`plugin.command` 的请求/响应结构不变。`kb` 闪退提示由既有错误文本推导，空 `/kb-stats` 结果现在显示为可能闪退。无需 wire-format 迁移。
- 1.2.1-rc.5.12：帧、端点、事件类型与错误码均未变化。`plugin.list.start_failures` 结构不变，但启用回滚与普通停用后都会保留，只有成功启动才清除。重启提示增加桌面端动作（`serve；桌面端关闭并重新打开 FeatherAgent`），首启 `serve` 在监听前预热 provider/storage。仍匹配旧的 `重启内核（serve）` 子串的客户端不受影响。
- 1.2.1-rc.5.11：帧、端点、事件类型与错误码均未变化。`plugin.list` 增量增加顶层 `start_failures` 映射（`{名称: {at_ms, attempts, error, exit?, stderr?, child_closed, spawn_probe?, job?}}`），它是宿主级历史，不依赖 `live[]`。60 秒 spawn 通道快速失败是内部行为；客户端仍看到既有的 `start_error` / `start_failure`，只是多了“重启内核（serve）”提示。模型默认 16,384 上下文与“先检索”提示词是内部策略，不是线上字段。WebUI 多文件上传复用 `file.attach` → `kb-add`，逐文件串行，无新端点。
- 1.2.1-rc.5.10H：帧、端点、事件类型与错误码均未变化。`plugin.selftest` 增量返回 `spawn_probe`（字符串）。`plugin.list.live[].start_failure` 增量携带 `spawn_probe`（字符串）与 `job`（与 `plugin.selftest` 相同的 `JobStatus` 对象）。provider 的 `context_window` → Ollama `num_ctx` 映射是内核/provider 内部行为，不是前端字段；spawn 创建标志降级也是内部行为，消费方只会看到新增的探测字符串。
- 1.2.1-rc.5.9：帧、端点、事件类型与错误码均未变化。面向模型的 `kb.search` 工具不再声明 `top_k`；内核剥离模型传入的 `top_k`，改用 `plugin_settings.kb.top_k`。插件结果仍为 `{query,model,top_k,hits:[…]}`。直接插件 RPC 与 TUI `kb-search` 仍可显式传 `top_k`。启动失败时 `start_error` 追加 `spawn 探测: …`；`JobStatus.summary()` 不再把 `total_terminated_processes=0` 判为句柄泄漏。均为增量/可观测性变化。
- 1.2.1-rc.5.7：没有新增帧、端点、事件类型或错误码。`plugin.selftest` 新增 `closed_attempts`（宿主生命周期累计的“失败且已显式关闭 Child”的尝试数）；`plugin.list.live[].start_failure` 新增 `child_closed:bool`；`JobStatus` 新增 `pid`（查询者进程；Windows 有值，其他平台为 null），启动行/摘要新增累计与终止计数。`Child` 表示法与 `close_child()` 均为内部实现。旧客户端可忽略这些增量字段。
- 1.2.1-rc.5.6：没有新增帧、端点、事件类型或错误码。新增 `plugin.selftest`，返回 `{ok,error,exit,stderr,elapsed_ms,manifest,reaped,job,live}`；失败时 `ok:false` 且有 `error`，`job` 始终存在（非 Windows 为全空默认对象）。`plugin.list.live[]` 增量增加 `start_failure`（`null` 或 `{at_ms, attempts, error, exit?, stderr?}`）；`start_error` 仍为字符串，旧客户端不受影响。可重试的永久 spawn 失败现在会在 `error` 中附带“重启内核”提示。
- 1.2.1-rc.5.5：没有新增帧、端点、事件类型或错误码。`plugin.list.live[]` 增量增加 `start_error`（`null` 或 `{at_ms, attempts, error}`）；`last_exit` 形状不变，并额外作为宿主级历史跨自动重启保留。按插件的生命周期串行化、4 次 spawn 窗口与同步退出记录均为内部行为。旧客户端可忽略这两个新增字段。
- 1.2.1-rc.5.4：没有新增帧、端点、事件类型或错误码。`plugin.list.live[]` 增量增加 `last_exit`（`null` 或 `{at_ms, code, success}`），旧客户端可忽略。插件 spawn/停机、`CREATE_NO_WINDOW`、spawn 重试与 stdin EOF 优雅停止均为内核内部生命周期行为。`kb` 导出增量增加扁平 `app_version`，导入把 `normalization` 统一为 `normalized`；导出包是插件数据，不是前端契约。
- 1.2.1-rc.5.3：`tool.*` 的技术故障（`Crashed`/`Io`/`Timeout`/`NotReady`，以及 RPC `-32000` 且消息含 `plugin crashed`/`not ready`/`未就绪`）会重启插件并重试一次；业务错误仍是 `tool.error`，不触发重启。新增 `/kb-export`、`/kb-import` 两条已声明命令，仍走既有 `plugin.command`；不改帧、端点、事件类型或错误码。`kb` 导出包只是插件数据文件，不是前端契约。
- 1.2.1-rc.5.2：`plugin.enable {enabled:true}` 现在先解析运行 spec、启动插件进程并完成 `initialize` 握手，成功后才返回 `enabled:true`；启动/握手失败会回滚注册表并返回 `ERR_INTERNAL`，不再谎报成功。响应形状不变；`plugin.disable` 仍是只注销。这是生命周期保证，不是新帧或新端点。
- 1.2.1-rc.5.1：`plugin.settings.values` 对缺失/`null` 字段回传声明默认值；`plugin.command.args` 必须是字符串；`plugin.enable` 尊重显式 `enabled:false`；`file.attach` 支持可选 `session`，返回 `rel`/`workspace`；`kb` 新增 `timeout_secs`（5–600，默认 120），embedding 使用独立超时。均为增量，帧、端点、事件类型与错误码未变。
- 1.2.1-rc.5：新增 `plugin.commands`、`plugin.command` 两个 RPC、可选 `manifest.tui_commands` 字段与插件侧 `tui.command` 方法，均为增量。新增内置 `kb` 插件（默认停用）与 `kb.search` 工具；只有 `kb` 启用时该工具才进入模型工具段，结果形如 `{query,model,top_k,hits:[{path,chunk,score,text}]}`。索引归插件所有（`data/knowledge-base/index.json`），不由内核持有。帧、端点、事件类型与错误码均未变化。
- 1.2.1-rc.4.6：没有新增帧、端点、事件类型或错误码。`model.message` 增加 `truncated: bool`（provider 结束原因为 `length` 时为 true），旧客户端可忽略。`config.get` / `config.set` 接受新增的 `max_output` 字段（默认 2048），属增量。`review.verdict` 字段不变。`bench --json` 是 CLI 诊断输出，不是 wire 方法：`gates` 现在只含布尔判定项，`platform`、`write_gate_status`、`write_gate_raw`、阈值与 `reliability` 移到 `diagnostics`；脚本需迁移读取位置。
- 1.2.1-rc.4.5：没有新增帧、端点、事件类型或错误码。`review.verdict` 字段不变，写文件任务只是产出 judge-only 判据。`bench --json` 结构不变，`gates` 内新增 `write_gate_status` / `write_gate_raw`。
- 1.2.1-rc.4.4：没有新增帧、端点、事件类型或错误码。写文件任务的 review 证据在既有载荷内增加 `tool.fs.write` 成功记录与文件正文；bench 停止/join 与临时目录清理属内部改动，`chat_scroll` 夹紧属 TUI 本地状态。`review.verdict` 的 `pass`/`failed`/`items`/`evidence`/`attempts`/`votes`/`artifacts` 字段不变。`bench --json` 结构不变，失败时 `error` 会返回明确的 `bench:boot_stop` / `bench:rpc_stop` 文本。
- 1.2.1-rc.4.3：没有新增帧、端点、事件类型或错误码。写文件任务的 review 文件内容证据属于引擎/插件内部输入，不是 wire 载荷；`ipc::try_connect` 与冷启动测量修正均为内部改动。对外方法、事件和状态值不变。
- 1.2.1-rc.4.2：没有新增帧、端点、事件类型或错误码。`bench --json` 把 `boot_gate_trusted` 从 `gates` 移到顶层 `advisory_gates`，与 `boot_gate_status`、`reliability` 同列；`metrics` 保留该诊断字段。上下文解析器也能恢复 XML 风格的 function/parameter 调用，Ollama provider 可从已累计流文本抢救；这是 provider 侧兼容，不是 wire 变更。均为增量。
- 1.2.1-rc.4.1：没有新增帧、端点、事件类型或错误码。`web.search|news|fetch` 的工具结果在 `artifact` / `artifact_kind` 之外增加 `audit_artifact`；审计文件位于 `<data>/web-artifacts/<session>/`。`review.guide` 增加 `final_artifact`，指向 `<data>/review-artifacts/<session>/<ms>-rubric-final.json`；`artifact` 仍指本次被接受的尝试。模型答案里的纯文本 `tool_call <name> {...}` 只是上下文解析器的兼容兜底，不是 wire 变更；标准 provider 仍应返回结构化 `tool_calls`。均为增量。
- 1.2.1-rc.4：`file.attach` / `file.prepare` 是 WebUI 所用 HTTP RPC `/rpc` 上的增量方法；请求 `{path}` 或 `{name,data_base64}`，返回 `{path,copied,source,name,bytes}`。错误为 `-32602` + `attachment_not_found|attachment_not_file|attachment_empty|attachment_too_large|attachment_write_failed|attachment_copy_failed|attachment_invalid_base64`。没有新增帧、端点或事件类型。`web.search|news|fetch` 结果可增加 `artifact` / `artifact_kind`；bench JSON 增加 `boot_gate_raw`、`boot_gate_trusted`、`boot_gate_status`、`reliability`；`tool.call` 增加 `attempt` 与 `call_index`；`must_include` 增加 `match` / `min_matches`。均为增量。
- 1.2.1-rc.3.6：没有新增 wire 消息、帧、端点或错误码。bench JSON 增加 `boot_percentiles_consistent`（同一组已排序样本保证 P50 ≤ P90）与 `gates.metrics_consistent`，均为增量字段。`review.warn` 可能报告某条 fixture 因 `must_not_include` 命中 `REVIEW-FINAL` / `REVIEW-START` / `<...>` / `__FILL` / `{{` / `}}` 而被整条丢弃。hardcheck 把 `must_include` 按空白/标点拆成词项匹配；只改提示词/内部判定，不改 wire 契约。英文 `-en` 二进制使用同一协议。
- 1.2.1-rc.3.5：没有新增 wire 消息、帧、端点或错误码。`review.parse_rubric` 输出新增 `advisory`（被排除在 hardcheck 与 judge 之外的主观判据 id）；`review.warn` 可能报告被丢弃的占位/示例条目（`已丢弃占位符/示例判据 …`）与主观降级。`must_include` 接受字符串数组，hardcheck 要求每个短语都出现。重试用尽后仍无可执行判据时，`review_prepare` 直接失败，不再继续。`GUIDE_SYSTEM` 占位符改为 `__FILL_*__`，只影响提示词文本，不影响 wire 契约。
- 1.2.1-rc.3.4：没有新增 wire 消息、帧、端点或错误码。`review.guide` 载荷增加 `artifact`（文件路径，写盘失败时为空字符串）。`review.verdict` 增加 `attempts`（judge 模型调用次数）、`votes`（完成票数，早停跳过第三票时为 2）、`artifacts`（judge 生成物路径）。guide 与 judge 的每次模型输出在解析前写入 `<data>/review-artifacts/<session>/`，best-effort，不会让门禁失败。rubric 解析现在同时接收用户输入，`criterion` / `check` / `must_include` / `must_not_include` 中的占位符，以及任务里没出现的 `REVIEW-FINAL` / `REVIEW-START` 都会被拒绝。设置字段未变。
- 1.2.1-rc.3.3：没有新增 wire 消息或字段。`review.hardcheck` / `review.judge` 为插件内部：字面/禁词/计数/glob/正则判据由 hardcheck 结案，只有描述型进 judge，描述型的答案原文证据规则不变。`review.warn` 文本对软 `min_points` 改为“按软判据接受…”，并说明有多少条描述型判据未评估。`plugins/review-gate/plugin.json` 新增 5 个设置声明（分流、pattern 引擎、票数、聚合、早停），经 `plugin.settings` 转述；`judge.votes` 只接受 1 或 3。bench JSON 新增 `boot_ms_p90`、`boot_sample_count`、`env.reliability` 与可选 `env.note`。帧、端点与错误码均未变化。
- 1.2.1-rc.3.2：没有新增消息或字段。`review.hardcheck`（插件内部，不是 wire）对 `min_points` 不足改为返回 `soft` 数组；引擎打 `review.warn`（`text` 以“min_points 机器计数不足，交 judge 复核”开头），并给 judge 输入追加机器计数提示，由 judge 按答案裁决，不再硬拒绝。`review.feedback.text` 改用 `〔1〕`/`〔2〕` 标注未通过项，不再出现裸 `c1:`；事件 payload（`round`/`failed`/`text`/`next_temperature`）不变。
- 1.2.1-rc.3.1：`review.guide`（25）、`review.verdict`（26）、`review.finished`（27）、`review.feedback`（28）之后新增 `review.warn`（29，payload `{text, model, attempts, retry?}`）。warn 只表示“用较弱判据评估”或“这次判据被拒并重试”，不表示门禁失败；只有描述项判据会走 judge-only 并告警，完全产不出判据仍以 `degraded` 收尾。`review.guide` payload 的 `attempts` 标明是第几次产出的判据；`review.guide` 插件调用新增可选 `feedback` 参数，用于回注上一轮校验错误。
- 1.2.1-rc.2.1：review-gate 启用且回合正常结束时，`chat.finished.status` 为 `ok`（approved）、`unapproved`（达到轮次上限仍未通过）或 `degraded`（guide/judge 连续两次失败）。payload 的 `review.status` 同步为 `approved|unapproved|degraded`；`review.verdict.items[]` 除 `evidence` 外新增 `criterion` 与 `check`。客户端不得再假设 `ok` 一定代表“已评审通过”。

- `chat.inject` 先写 `user.message`（`source:"steer"`、`during_turn:true`），再打断当前生成；若会话空闲返回业务错误，请改用 `chat.send`。
- 压缩写 `context.compacted` 事件（码 24），payload 含 `summary` / `covers_until_seq` / `compacted_events` / `before_chars` / `after_chars`；模型视图只保留 cutoff 之后的事件，旧原文仍在 append-only 日志。
- `web.search` / `web.fetch` / `web.news` / `web.suggest` / `web.status` 在 `search_provider=none` 时不出现；`local` 不需要 key，`deepseek` 仍需 key。网页返回一律 `untrusted:true`。本地搜索为零 Key，DeepSeek 计费详见 `docs/v1.2.0-rc.1-变更说明.zh-CN.md` §2。
- `web.search` / `web.news` 的 `count` 在 schema 中声明为 `integer`；小模型发送数字字符串（如 `"5"`）时，内核在转发插件前归一化为整数并保留原 `tool.call` 参数，客户端不应依赖字符串类型。
