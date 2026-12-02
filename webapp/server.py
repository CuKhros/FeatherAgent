#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Web 服务

三条路由：
    GET  /            静态页面（webapp/static/index.html）
    POST /rpc         JSON-RPC 2.0，方法见 rpc.py
    GET  /events      SSE 事件流，对话过程中的模型输出从这里推送

为什么用 SSE 而不是 WebSocket
-----------------------------
前端的 rpc() 本来就是「WebSocket 不通就走 HTTP」的双通道设计，
SSE 是它已经支持的回退路径。用 SSE 不需要给前端加任何代码，
而且 SSE 是纯 HTTP，穿透代理和防火墙比 WebSocket 省心。

SSE 的两个细节
--------------
1. 必须带 `retry:` 和定期心跳。没有心跳的话，中间的代理会在 60 秒后
   掐断空闲连接，浏览器重连时对话刚好结束，事件就丢了。
2. 客户端断开时会抛 BrokenPipeError，这是正常的，不能当错误处理，
   否则关闭标签页会在日志里刷一堆异常。
"""

from __future__ import annotations

import json
import mimetypes
import queue
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from . import rpc
from .events import bus

STATIC = Path(__file__).resolve().parent / "static"

# 页面里 {{VERSION}} 的填充值。这是衍生特供版自己的版本号，
# 不再跟随上游 Cargo.toml，避免与原版 1.2.1-rc 线混淆。
APP_VERSION = "1.1.1-Web-SuperKB-SP"

# 网页版不需要 token：它只监听本机，且没有对外暴露的写操作。
# Rust 内核那套 token 是为了防本机其他进程随便调，这里保持同样的思路，
# 但允许为空（前端拿不到 token 时会用空串）。
SAFE_SUFFIX = {".html", ".css", ".js", ".png", ".ico", ".svg", ".json", ".woff2"}


class Handler(BaseHTTPRequestHandler):
    server_version = "FeatherAgentWeb/1.1.1-Web-SuperKB-SP"
    protocol_version = "HTTP/1.1"

    # ---- 基础响应 ----

    def _send(self, code: int, body: bytes, ctype: str) -> None:
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if self.command != "HEAD":
            try:
                self.wfile.write(body)
            except (BrokenPipeError, ConnectionResetError):
                pass

    def _json(self, obj, code: int = 200) -> None:
        self._send(code, json.dumps(obj, ensure_ascii=False).encode("utf-8"),
                   "application/json; charset=utf-8")

    def _error(self, code: int, msg: str) -> None:
        self._json({"error": msg}, code)

    # ---- 路由 ----

    def do_HEAD(self) -> None:
        self.do_GET()

    def do_GET(self) -> None:
        parsed = urllib.parse.urlparse(self.path)
        route = parsed.path

        if route in ("/", "/index.html"):
            return self._static("index.html")
        if route == "/index.en.html":
            return self._static("index.en.html")
        if route == "/events":
            return self._sse()
        if route == "/health":
            return self._json({"ok": True})

        return self._static(route.lstrip("/"))

    def do_POST(self) -> None:
        route = urllib.parse.urlparse(self.path).path
        if route != "/rpc":
            return self._error(404, "not found")

        try:
            n = int(self.headers.get("Content-Length") or 0)
            req = json.loads(self.rfile.read(n).decode("utf-8") or "{}")
        except Exception as e:
            return self._json({"jsonrpc": "2.0", "id": None,
                               "error": {"code": -32700, "message": str(e)}})

        method = req.get("method", "")
        rid = req.get("id")
        try:
            result = rpc.dispatch(method, req.get("params") or {})
            self._json({"jsonrpc": "2.0", "id": rid, "result": result})
        except Exception as e:
            # 把异常类型和消息一起返回，前端能直接显示给用户，
            # 比只回 "内部错误" 有用得多
            self._json({"jsonrpc": "2.0", "id": rid,
                        "error": {"code": -32603,
                                  "message": f"{type(e).__name__}: {e}"}})

    # ---- 静态资源 ----

    def _static(self, name: str) -> None:
        if not name:
            name = "index.html"

        target = (STATIC / name).resolve()
        try:
            target.relative_to(STATIC.resolve())
        except ValueError:
            return self._error(403, "forbidden")

        if not target.is_file() or target.suffix.lower() not in SAFE_SUFFIX:
            # 单页应用：未知路径回落到首页，而不是 404 白屏
            if "." not in name:
                target = STATIC / "index.html"
            if not target.is_file():
                return self._error(404, "not found")

        ctype = mimetypes.guess_type(str(target))[0] or "application/octet-stream"
        if ctype.startswith("text/") or ctype in ("application/javascript",
                                                   "application/json"):
            ctype += "; charset=utf-8"
        try:
            body = target.read_bytes()
        except OSError:
            return self._error(404, "not found")

        # HTML 里的 {{VERSION}} 必须在这里替换掉。
        # 这个占位符原本由 Rust 内核在运行时填充，网页版如果照原样返回，
        # 页面上就会显示成字面量 v{{VERSION}}。
        if target.suffix.lower() in (".html", ".htm"):
            body = (body.decode("utf-8")
                    .replace("{{VERSION}}", APP_VERSION)
                    .encode("utf-8"))

        self._send(200, body, ctype)

    # ---- SSE ----

    def _sse(self) -> None:
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream; charset=utf-8")
        self.send_header("Cache-Control", "no-cache, no-transform")
        self.send_header("Connection", "keep-alive")
        self.send_header("X-Accel-Buffering", "no")
        self.end_headers()

        q = bus.subscribe()
        try:
            # 告诉浏览器断线后 3 秒重连
            self.wfile.write(b"retry: 3000\n\n")
            self.wfile.flush()

            last_beat = time.time()
            while True:
                try:
                    ev = q.get(timeout=15)
                    # 必须包成 {"method":"event","params":{...}}。
                    # 前端 handleNotification 第一行就是 if (v.method !== "event") return，
                    # 直接推扁平的 {kind,payload} 会被整条丢掉——表现成
                    # 「发消息后界面不动，刷新一下才看到回复」。
                    frame = {"jsonrpc": "2.0", "method": "event", "params": ev}
                    data = json.dumps(frame, ensure_ascii=False)
                    self.wfile.write(f"data: {data}\n\n".encode("utf-8"))
                    self.wfile.flush()
                except queue.Empty:
                    # 心跳：注释行不会被前端解析成事件，只用来保活
                    self.wfile.write(b": ping\n\n")
                    self.wfile.flush()
                    last_beat = time.time()
        except (BrokenPipeError, ConnectionResetError, OSError):
            # 客户端关页面，正常退出，不记错误
            pass
        finally:
            bus.unsubscribe(q)

    # ---- 日志 ----

    def log_message(self, fmt: str, *args) -> None:
        # 只记录错误，静态资源每次请求都打一行会把终端刷满
        if args and str(args[1]).startswith(("4", "5")):
            import sys
            sys.stderr.write("[web] %s %s\n" % (self.log_date_time_string(), fmt % args))


def serve(host: str, port: int) -> ThreadingHTTPServer:
    srv = ThreadingHTTPServer((host, port), Handler)
    srv.daemon_threads = True
    return srv
