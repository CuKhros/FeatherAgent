# 项目结构说明

本目录包含两个功能互补的模块，不是一个项目的两个版本。

## 两块东西

| 模块 | 位置 | 语言 | 定位 |
|---|---|---|---|
| **Agent 内核** | `src/` `web/` `plugins/` | Rust | 编排、插件运行时、工具调度 |
| **知识库工作台** | `kb/` | Python | 文档解析、入库、混合检索、问答 |

## 为什么保留两套

FeatherAgent 自带的 `kb` 插件是 **Rust 内置的轻量向量库**，索引存在
`data/knowledge-base/index.json`，为的是让 agent 在多步任务中途按需查资料。
它的优点是零额外进程、随内核启动；代价是只吃 UTF-8 纯文本，
单文件 8 MiB、单库 20000 chunks 封顶，且无法处理 Word 的表格与图片。

`kb/` 解决的是另一类问题：把一堆 .doc / .docx / .md 批量整理成可检索的知识库，
需要处理合并单元格、提取图片、保留标题层级、增量更新。这部分用 Python 生态
（python-docx / LanceDB）做，比在 Rust 里重写一遍现实得多。

**两者不是重复实现，是上下游关系**：`kb/` 负责把原始文档变成可检索的库，
Agent 负责在任务中使用这些知识。

## 各自怎么用

**知识库工作台**（现在就能跑）：

```
双击 kb\启动.bat
```

会自动起服务并打开 http://127.0.0.1:8899，界面上有「文档」和「问答」两个标签页。

入库新文档：

```bash
cd kb
python ingest.py --src ./data/docs --db ./data/kbdb --assets ./data/assets
```

**Agent 内核**（需要编译）：

```bash
cargo build --release
./target/release/featheragent serve --provider provider-ollama --model kb-analyst
```

本机当前**没有 Rust 工具链**，主体部分尚未编译验证。

## 数据存放

| 模块 | 位置 | 格式 |
|---|---|---|
| Agent kb 插件 | `data/knowledge-base/index.json` | 单文件 JSON |
| kb 工作台 | `kb/data/kbdb/` | LanceDB + BM25 索引 |

**两者格式不兼容**，各自独立。不要把 kb 的库指给 Agent 插件，反之亦然。

## 如果要真正打通

FeatherAgent 的插件契约兼容 MCP（stdio JSON-RPC）。可行的做法是写一个
MCP 服务，把 `kb` 的检索接口包成工具暴露给内核：

```
FeatherAgent 内核
      ↓ MCP (stdio)
  kb-mcp-bridge          ← 待实现
      ↓ HTTP
  kb 的 /api/ask 或新增 /api/search
```

这样 agent 在任务中就能调用「查知识库」这个工具，复用已经验证过的混合检索。
目前 `kb/preview.py` 已经有 `/api/ask` 和 `/api/kb-stats`，补一个
`/api/search`（只检索不生成）就能直接对接。

**这一步没做**，因为需要先编译 Rust 主体才能验证，而本机缺工具链。

## 目录速览

```
FeatherAgent-main/
├── src/                  Rust 源码
├── web/                  Agent 的 WebUI（已改黑灰主题）
├── plugins/              内置插件（含 kb 插件）
├── docs/                 设计文档
├── preview.html          视觉预览页（静态，不参与构建）
│
├── kb/                   ← 知识库工作台
│   ├── 启动.bat
│   ├── 使用说明.md
│   ├── word_reader.py    Word 解析
│   ├── exporter.py       导出 MD/HTML/DOCX
│   ├── ingest.py         入库
│   ├── query.py          命令行问答
│   ├── preview.py        Web 服务
│   ├── web/              前端
│   ├── data/             docs / kbdb / assets
│   ├── tools/            诊断脚本
│   └── legacy/           早期下载脚本
│
└── Cargo.toml
```

## 注意

修改 `web/` 下的 `style.css`、`app.js`、`index.html` 后**必须重新 `cargo build`**，
因为这些文件在 `src/bin/webui.rs` 里是用 `include_str!` 编译期嵌进二进制的，
替换源文件对已编译的 exe 无效。

`kb/` 的修改则不需要编译，Python 直接生效。
