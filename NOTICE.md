# NOTICE

本仓库 `FeatherAgent-兼容性知识库网页优化特供版` 分支是
[CuKhros/FeatherAgent](https://github.com/CuKhros/FeatherAgent)（轻羽）的衍生版本。

| 项目 | 说明 |
|---|---|
| 衍生版本号 | `v1.1.1-Web-SuperKB-SP` |
| 上游基线 | tag `v1.2.1-rc.5.19`（commit `a011f5b`，2026-12-02，已 rebase 到上游最新 main） |
| 上游协议 | MIT License（`LICENSE` 文件原文完整保留） |
| 衍生部分协议 | MIT License（同文件末尾的衍生版本声明） |
| 衍生内容版权 | 归特供版贡献者所有 |

## 衍生改动范围

在上游 Rust 内核（`src/`，完整保留、可选编译）之外，新增了：

- `webapp/` —— Python 网页版后端（HTTP + JSON-RPC + SSE），浏览器访问入口
- `webapp/static/` —— 单页前端：会话管理、深度思考开关、流式输出、停止生成、
  历史删除、知识库弹层、索引创建
- `kb/` —— LanceDB + BM25 混合检索的知识库工作台（doc/docx 解析、表格还原、
  图片提取、多库 RRF 检索、MCP 桥接）
- `tools/make_standalone.py` —— 单文件离线预览生成器（`FeatherAgent-独立预览.html`）
- `tests/ui/` —— jsdom 前端回归测试
- 顶栏版本号 `v1.1.1-Web-SuperKB-SP` 由 `webapp/server.py` 的 `APP_VERSION` 启动时注入

上游原有文档全部保留：`docs/`（含归档的原生版文档 `docs/archive/`）、
`CHANGELOG.md`、`CODE_OF_CONDUCT*`、`CONTRIBUTING*`、`SECURITY*`。
本特供版的改动记录见 `CHANGELOG.zh-CN.md` 顶部 `v1.1.1-Web-SuperKB-SP` 小节。

## 上游致谢

感谢 [CuKhros/FeatherAgent](https://github.com/CuKhros/FeatherAgent)
提供了优秀的本地小模型 Agent 内核。本分支的所有改进都构建在该项目之上。
