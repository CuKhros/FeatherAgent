# FeatherAgent · 兼容性知识库网页优化特供版

版本 `v1.1.1-Web-SuperKB-SP`（基于上游 tag `v1.2.1-rc.5.19`）。

把 Agent 内核的能力搬进浏览器。开箱即用，不需要编译。

```bash
python -m webapp
# 打开 http://127.0.0.1:8800
```

> 本项目基于 [CuKhros/FeatherAgent](https://github.com/CuKhros/FeatherAgent)（轻羽）改造，
> 上游基线为 tag `v1.2.1-rc.5.19`（已 rebase 到上游最新 main）。
> 上游 rc.5.14～rc.5.19 的改动（plugin.recover 免重启修复、kb 双开关、provider token 统计、
> CPU offload 语义、tool 插件通用开关与 /kb-clear 等）均已继承；详见
> [CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md) 的上游记录段。
> 原项目的 Rust 内核完整保留在 `src/`，相关文档归档在 `docs/archive/`。
> 版本来源与改动范围见 [NOTICE.md](NOTICE.md)。

---

## 两种运行方式

项目同时支持两种形态，共用同一套前端和同一套 RPC 方法名。

| | 网页版 | 原生版 |
|---|---|---|
| 入口 | `python -m webapp` | `cargo build --release` |
| 依赖 | Python 3.12 + Ollama | Rust 工具链 + MinGW |
| 启动 | 秒级 | 首次编译几分钟 |
| 内核 | Python 实现（`webapp/`） | Rust 实现（`src/`） |
| 适用 | 日常使用、演示、二次开发 | 需要完整插件运行时 |

**网页版是推荐入口。** 它实现了对话、会话管理、配置、上下文统计、知识库检索；
原生版额外提供插件沙箱、多步工具编排、MCP 协议支持等能力。

---

## 目录结构

```
FeatherAgent-main/
├── 启动.bat                ★ 一键启动（Windows）
├── config.json             配置（首次启动从 example 自动生成）
├── config.example.json     配置样例
├── requirements.txt        依赖清单
│
├── webapp/                 ★ 网页版后端（浏览器访问的入口）
│   ├── __main__.py         启动入口（python -m webapp）
│   ├── server.py           HTTP：静态资源 / RPC / SSE
│   ├── rpc.py              RPC 方法实现（业务逻辑）
│   ├── llm.py              Ollama 客户端
│   ├── store.py            会话与上下文持久化
│   ├── config.py           配置读写
│   ├── events.py           事件广播
│   ├── watcher.py          开发模式文件监听
│   └── static/             ★ 前端资源（全部 HTML/CSS/JS）
│       ├── index.html      主界面（中文）
│       ├── index.en.html   主界面（英文）
│       ├── style.css       全局样式
│       ├── app.js          交互逻辑（中文）
│       ├── app.en.js       交互逻辑（英文）
│       └── preview.html    纯静态视觉预览
│
├── kb/                     知识库工作台（独立模块）
│   ├── ui/index.html       知识库界面
│   ├── preview.py          知识库 Web 服务
│   ├── ingest.py           文档入库
│   ├── query.py            检索与问答
│   ├── mcp_bridge.py       MCP 协议桥接
│   ├── data/samples/       示例文档
│   └── 使用说明.md
│
├── src/                    Rust 内核源码（保留，可选编译）
├── plugins/                插件声明清单
├── docs/                   设计文档 + 归档
│   └── FeatherAgent-standalone.html   单文件离线预览
├── scripts/  tools/  tests/
└── data/                   运行数据（不入库）
```

---

## 快速开始

### 1. 准备环境

```bash
# Python 3.12（不要用 3.14，部分依赖还没轮子）
python --version

# 依赖
pip install -r requirements.txt
```

### 2. 启动模型服务

双击桌面 Ollama 图标，确认托盘出现。默认地址 `http://127.0.0.1:11434`。

需要两个模型：

```bash
ollama list                          # 查看已有
ollama pull kb-analyst               # 对话模型（或你自己的）
ollama pull bge-m3                   # 嵌入模型（知识库用）
```

### 3. 启动网页版

```bash
python -m webapp
```

或双击 **`启动.bat`**。脚本会自动检查 Python、依赖、配置文件、Ollama，
逐项打印结果后启动服务并打开浏览器。

```bash
启动.bat          # 开发模式：改前端文件自动刷新
启动.bat prod     # 生产模式：不监听文件
```

---

## Web 端模块划分

### 页面

单页应用，三个区域：

| 区域 | 内容 | 对应代码 |
|---|---|---|
| 顶栏 | 品牌、会话状态、连接状态、设置/插件入口 | `index.html` header |
| 左栏 | 会话列表 + 新建入口 | `app.js` `renderSessions()` |
| 主区 | 消息流 + 输入框 + 右下角状态条 | `app.js` `addMessage()` `send()` |
| 右栏 | 上下文预算、分层统计 | `app.js` `refreshCtx()` |
| 弹层 | 设置页、插件管理、危险工具确认 | `index.html` `.settings-page` `.modal` |

### 前后端数据流

```
浏览器                      webapp/server.py              Ollama
   │                              │                          │
   ├─ POST /rpc {config.get} ────►│ rpc.dispatch()           │
   │◄──────────── result ─────────┤                          │
   │                              │                          │
   ├─ POST /rpc {chat.send} ─────►│ 起后台线程                │
   │◄──────── {run: "run-xx"} ────┤                          │
   │                              ├── POST /api/chat ───────►│
   │                              │◄───── NDJSON 流 ─────────┤
   ├─ GET /events (SSE) ─────────►│                          │
   │◄── data: {kind:model.message}┤ 广播事件                  │
   │◄── data: {kind:chat.finished}┤                          │
```

**关键约束**：前后端的方法名和字段名与 Rust 内核完全一致（见 `src/server/mod.rs::dispatch`）。
这样 `app.js` 不需要为两种运行方式写任何分支判断。

### 后端模块职责

| 文件 | 只做一件事 |
|---|---|
| `server.py` | HTTP 路由、静态托管、SSE 长连接 |
| `rpc.py` | 方法分发与业务逻辑，不碰 HTTP |
| `llm.py` | 说 Ollama 的 HTTP 接口，不关心调用方是谁 |
| `store.py` | 会话持久化与上下文估算，不调模型 |
| `config.py` | 配置读写，不做路径展开 |
| `events.py` | 事件广播，不知道事件含义 |

---

## 配置

`config.json` 放在项目根，网页版与原生版共用。

```json
{
  "provider": "ollama",
  "base_url": "http://127.0.0.1:11434",
  "model": "kb-analyst",
  "embed_model": "bge-m3-cpu",
  "temperature": 0.7,
  "context_window": 16384,
  "kb_enabled": true,
  "kb_db": "kb/data/kbdb"
}
```

也可以在设置页里改，保存后写回同一份文件。
缺失的字段会用默认值补齐，所以老配置文件升级后不会启动失败。

---

## 知识库

`kb/` 是一个独立的文档工作台：把 Word / Markdown 整理成可检索的库。

```bash
cd kb
python ingest.py --src ./data/docs --db ./data/kbdb --assets ./data/assets
```

网页版通过 `kb.search` 方法调用它。详见 [kb/使用说明.md](kb/使用说明.md)

知识库有自己的界面（`kb/启动.bat`，端口 8899），用于浏览文档解析结果；
与网页版的对话界面是两个独立服务，功能不同，不重复。。

**与 Rust 内核自带 kb 插件的区别**：`kb/` 用 LanceDB + BM25 混合检索，
支持 .doc 解析、表格还原、图片提取；内核插件是轻量向量库，只吃 UTF-8 纯文本。
两者数据格式不兼容，各自独立。详见 [docs/INTEGRATION.md](docs/INTEGRATION.md)。

---

## 回归测试

改完前端后跑一遍（需要先 `npm i jsdom` 一次）：

```bash
node tests/ui/ui_test.js
```

它会用 jsdom 真实加载页面、执行 app.js、模拟点击，检查：
初始化是否报错、事件是否绑定、加号菜单能否打开、数据库弹层能否展开、
侧栏两态是否生效。**只看元素是否存在是不够的**——曾经出现过元素齐全
但互相覆盖导致点击无效的情况。

## 已知限制

- **不支持上下文压缩**：`context.compact` 直接返回不支持，而不是假装修剪过
- **不支持插件运行时**：插件面板只展示 `plugins/*/plugin.json` 的声明，不能真正加载
- **无鉴权**：默认只听 `127.0.0.1`。用 `--host 0.0.0.0` 暴露到局域网前请自行加反代和认证

流式输出、深度思考、停止生成、历史删除、索引创建均已在本版本实现，
细节见 [CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md)。

---

## 许可

MIT，见 [LICENSE](LICENSE)。上游原始版权归 CuKhros / FeatherAgent 作者所有；
本特供版的衍生改动按 MIT 发布，来源与范围见 [NOTICE.md](NOTICE.md)。
