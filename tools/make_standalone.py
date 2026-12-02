#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
生成自包含的单文件 HTML 预览

    python tools/make_standalone.py

产出 FeatherAgent-独立预览.html：双击即可打开，CSS / JS / 图片全部内联，
并注入一层 fetch 拦截器喂假数据，所以界面是「活的」——会话列表、消息、
上下文面板都有内容，能点能看，只是不会真的调模型。

为什么需要它
------------
webapp/static/index.html 是给服务用的：资源走绝对路径（/style.css）、
版本号由服务端替换（{{VERSION}}）。直接在编辑器或浏览器里打开源文件，
必然样式全失、版本号显示成模板占位符。

这个脚本把三件事一次做完：内联资源、替换占位符、mock 掉 RPC。
"""
from __future__ import annotations

import base64
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STATIC = ROOT / "webapp" / "static"
OUT = ROOT / "FeatherAgent-独立预览.html"

VERSION = "1.1.1-Web-SuperKB-SP"

# ---------------------------------------------------------------- 假数据

MOCK_JS = r"""
<script>
/* ---- 单文件预览用的 RPC 拦截层 ----
   把 fetch('/rpc') 拦下来，按方法名返回固定数据。
   这样界面看起来是满的，但不会真的发请求——离线可用。 */
(function () {
  const SESSIONS = [
    { id: "sess-2026-1202-kb",     workspace: "kb-workspace", turns: 18, updated: "2026-12-02T00:20:00Z" },
    { id: "sess-2026-1201-audit",  workspace: "exam-lab",     turns: 42, updated: "2026-12-01T23:05:00Z" },
    { id: "sess-2026-1130-docx",   workspace: "kb-workspace", turns: 7,  updated: "2026-11-30T19:12:00Z" }
  ];

  const EVENTS = [
    { kind: "user.message", payload: { text: "帮我看一下 Nginx 访问日志里这几条是不是 SQL 注入扫描，并把判断依据整理成表。" } },
    { kind: "tool.result",  payload: { name: "read_file", result: { status: "ok", content: "logs/access.log → 200 OK · 14823 bytes" } } },
    { kind: "model.message", payload: { text:
      "结论：**是扫描**，且属于自动化工具批量探测，不是针对性攻击。\n\n" +
      "### 判断依据\n\n" +
      "| 字段 | 特征 | 判定 |\n" +
      "| --- | --- | --- |\n" +
      "| `request` | 参数含 `' OR 1=1--` | 确定 |\n" +
      "| `status` | 集中返回 200 / 500 | 推测 |\n" +
      "| `user_agent` | sqlmap/1.8.2 | 确定 |\n\n" +
      "建议把该源 IP 加入临时封禁，并检查同网段是否有其他主机被扫。\n\n" +
      "```\nawk '{print $1}' access.log | sort | uniq -c | sort -rn | head\n```\n\n" +
      "> 注意：状态码 500 也可能来自应用自身异常，需要结合时间线区分。" } },
    { kind: "user.message", payload: { text: "顺便给出封禁用的 iptables 命令。", source: "steer" } },
    { kind: "model.message", payload: { text: "iptables -I INPUT -s 203.0.113.42 -j DROP" } }
  ];

  const CTX = { snapshot: {
      model: "kb-analyst", turns: 14,
      task_state: { goal: "研判 Nginx 日志中的 SQL 注入扫描" },
      stats: { total_tokens: 6214, system_tokens: 412, tools_tokens: 936, skills_tokens: 0,
               history_tokens: 4302, summary_tokens: 388, recall_tokens: 176,
               layers: { l1_window_messages: 9, l2_summary_cards: 2,
                         l3_task_state_tokens: 120, l4_recalled_items: 3 } }
    }, state: "idle", turn: 3 };

  const CONFIG = { provider: "ollama", base_url: "http://127.0.0.1:11434",
    model: "kb-analyst", embed_model: "bge-m3", temperature: 0.7,
    context_window: 16384, max_turns: 6, workspace_root: "", auto_allow_safe: true,
    kb_enabled: true, kb_db: "kb/data/kbdb" };

  const PLUGINS = { registry: [
      { name: "kb", version: "1.2.1-rc.5.13", enabled: true, category: "knowledge",
        capabilities: ["kb.search", "kb.index"] },
      { name: "provider-ollama", version: "1.2.1", enabled: true, category: "provider",
        capabilities: ["provider.models"] },
      { name: "search", version: "1.2.1", enabled: false, category: "search",
        capabilities: ["local_search"] }
    ], live: [] };

  function reply(method, params) {
    switch (method) {
      case "initialize":       return { ok: true, runtime: "standalone", ollama: true, version: "%VERSION%" };
      case "session.list":     return { sessions: SESSIONS };
      case "session.resume":   return { workspace: "kb-workspace", total: EVENTS.length, events: EVENTS };
      case "session.create":   return { id: params.id || "sess-preview-new", workspace: "default" };
      case "ctx.inspect":      return CTX;
      case "config.get":       return CONFIG;
      case "config.set":       return CONFIG;
      case "provider.models":  return { models: ["kb-analyst", "bge-m3"] };
      case "plugin.list":      return PLUGINS;
      case "workspace.list":   return { workspaces: [
                                  { name: "default", path: "default" },
                                  { name: "kb-workspace", path: "kb-workspace" },
                                  { name: "exam-lab", path: "exam-lab" }] };
      case "chat.send":        return { run: "run-preview" };
      default:                 return {};
    }
  }

  const realFetch = window.fetch.bind(window);
  window.fetch = function (url, opts) {
    const u = String(url);
    if (u.indexOf("/rpc") !== -1) {
      let req = {};
      try { req = JSON.parse(opts && opts.body ? opts.body : "{}"); } catch (e) {}
      const result = reply(req.method || "", req.params || {});
      return Promise.resolve(new Response(
        JSON.stringify({ jsonrpc: "2.0", id: req.id, result: result }),
        { status: 200, headers: { "Content-Type": "application/json" } }));
    }
    return realFetch(url, opts);
  };

  /* 没有后端，SSE 会一直重连并刷控制台。这里给个假 EventSource，
     让前端的连接状态显示正常，也顺便抑制重连噪音。 */
  window.EventSource = function (url) {
    this.onopen = null; this.onmessage = null; this.onerror = null; this.readyState = 1;
    const self = this;
    setTimeout(function () { if (self.onopen) self.onopen({}); }, 200);
    this.close = function () { self.readyState = 2; };
  };

  window.__FEATHER_STANDALONE__ = true;
  console.log("[预览] 单文件模式：RPC 走本地假数据，不会调用真实模型");
})();
</script>
"""


def b64(path: Path) -> str:
    return "data:image/png;base64," + base64.b64encode(path.read_bytes()).decode()


def main() -> int:
    html = (STATIC / "index.html").read_text(encoding="utf-8")
    css = (STATIC / "style.css").read_text(encoding="utf-8")
    js = (STATIC / "app.js").read_text(encoding="utf-8")

    # 1) 版本号占位符
    html = html.replace("{{VERSION}}", VERSION)

    # 1.5) 移除 file:// 自动跳转脚本
    #      index.html 里有一段「检测到 file 协议就跳到 8800」的守卫，
    #      那是给服务版用的。单文件版必须删掉，否则双击的瞬间就跳走了。
    html = re.sub(
        r'<script>\s*//[^\n]*file://[\s\S]{0,400}?location\.replace\([^)]*\);\s*\}\s*</script>',
        "", html, count=1)
    # 兜底：正则没命中时按特征串再删一次
    if "location.protocol === \"file:\"" in html:
        html = re.sub(r'<script>[\s\S]{0,600}?location\.protocol === "file:"[\s\S]{0,600}?</script>',
                      "", html, count=1)

    # 2) 内联样式表
    #    用 lambda 而不是直接传字符串：CSS/JS 内容里含有 \s \n 这类反斜杠序列，
    #    直接当替换串会被 re 当成转义模板解析，报 "bad escape"
    html = re.sub(
        r'<link[^>]*rel="stylesheet"[^>]*>',
        lambda m: "<style>\n" + css + "\n</style>",
        html, count=1)

    # 3) 内联图片（logo / favicon）—— 路径可能是 /logo.png 也可能是不带斜杠的
    for name in ("logo.png", "logo-tile.png"):
        f = STATIC / name
        if not f.exists():
            continue
        data = b64(f)
        html = html.replace(f'src="/{name}"', f'src="{data}"')
        html = html.replace(f'src="{name}"', f'src="{data}"')

    html = re.sub(r'<link[^>]*rel="icon"[^>]*>', "", html, count=1)
    html = re.sub(r'<link[^>]*rel="apple-touch-icon"[^>]*>', "", html, count=1)

    # 4) 先塞 mock，再塞真实逻辑（顺序不能反，否则 app.js 已经发完请求了）
    mock = MOCK_JS.replace("%VERSION%", VERSION)
    html = html.replace("</head>", mock + "</head>", 1)

    # 5) 内联主脚本：src 可能是 "/app.js" 也可能是 "app.js"，且带 defer
    html = re.sub(r'<script[^>]*src="/?app\.js"[^>]*>\s*</script>',
                  lambda m: "<script>\n" + js + "\n</script>",
                  html, count=1)

    OUT.write_text(html, encoding="utf-8")

    size = OUT.stat().st_size
    print("=" * 58)
    print("  已生成单文件预览")
    print("=" * 58)
    print(f"  文件 : {OUT.name}")
    print(f"  大小 : {size / 1024:.1f} KB")
    print(f"  内联 : style.css ({len(css)/1024:.0f}K) + app.js ({len(js)/1024:.0f}K) + 图片")
    print()
    print("  直接双击打开即可，不需要启动服务。")
    print("  注意：数据是假的，发消息不会有真实回复。")
    print("  要真正对话请运行：python -m webapp  → http://127.0.0.1:8800")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
