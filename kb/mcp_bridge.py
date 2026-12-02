#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
知识库 MCP 桥接

把 kb 的检索与问答能力通过 JSON-RPC 暴露出去，供 Agent 客户端调用。

    python mcp_bridge.py                    # 自动检测分帧方式
    python mcp_bridge.py --framing line     # 强制标准 MCP（换行分隔）
    python mcp_bridge.py --framing length   # 强制 FeatherAgent（4字节长度前缀）
    python mcp_bridge.py --selftest         # 本地自检，不需要客户端

为什么要做双模
--------------
标准 MCP 用「一行一个 JSON」分帧；FeatherAgent 的插件契约
（src/proto/frame.rs）用「u32 小端长度 + body」分帧。
两者 JSON-RPC 的语义完全一致，只差外壳。

所以这里不在协议层二选一，而是把分帧做成可插拔的：
读第一帧时看前 4 个字节——如果它按小端解释是一个合理的长度，
且紧随其后的字节能解析成 JSON，就是长度帧；否则退回按行读。
这样同一份代码既能被 Claude Desktop / Cursor 这类客户端直接用，
也能被 FeatherAgent 当插件 spawn。

三个约束
--------
1. stdout 只能出现 JSON-RPC 报文。任何 print / 日志都必须走 stderr，
   否则客户端会把日志当成报文解析，直接崩。
2. 检索失败要返回结构化错误而不是抛异常：Agent 拿到错误能自己决定
   是换个说法重试还是跳过这一步，抛异常只会让整个回合挂掉。
3. 每次调用重新取 db 句柄。LanceDB 的连接跨进程/跨线程复用时行为不稳，
   而这里调用频率很低，重新 open 的代价可以忽略。
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
import traceback
from pathlib import Path
from typing import Any

# 保证能 import 同目录的 query / word_reader
sys.path.insert(0, str(Path(__file__).resolve().parent))

try:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
except Exception:
    pass

PROTOCOL_VERSION = "2024-11-05"
SERVER_NAME = "kb-bridge"
SERVER_VERSION = "1.0.0"

DB_DEFAULT = str(Path(__file__).resolve().parent / "data" / "kbdb")

MAX_FRAME = 64 * 1024 * 1024       # 64 MB 上限，防止长度字段被读坏后死等


# ---------------------------------------------------------------- 日志

def log(msg: str) -> None:
    """所有诊断信息走 stderr，绝不能污染 stdout 的报文流。"""
    sys.stderr.write(f"[kb-bridge] {msg}\n")
    sys.stderr.flush()


# ---------------------------------------------------------------- 分帧

class Framer:
    """在「换行分帧」和「长度前缀分帧」之间自动切换。"""

    def __init__(self, stream, mode: str = "auto"):
        self.stream = stream
        self.mode = None if mode == "auto" else mode
        self._pending: Any = None

    def _read_exact(self, n: int) -> bytes:
        buf = b""
        while len(buf) < n:
            chunk = self.stream.read(n - len(buf))
            if not chunk:
                raise EOFError
            buf += chunk
        return buf

    def read(self) -> dict | None:
        if self._pending is not None:
            obj, self._pending = self._pending, None
            return obj

        try:
            if self.mode == "length":
                return self._read_length_frame()

            if self.mode == "line":
                line = self.stream.readline()
                if not line:
                    return None
                line = line.strip()
                return json.loads(line) if line else None

            # auto：先探 4 字节
            head = self._read_exact(4)
            n = struct.unpack("<I", head)[0]
            if 0 < n < MAX_FRAME:
                try:
                    body = self._read_exact(n)
                    obj = json.loads(body)
                    self.mode = "length"
                    log("分帧方式: length-prefix")
                    return obj
                except (UnicodeDecodeError, json.JSONDecodeError):
                    # 不是长度帧，把已读的字节当行首继续
                    rest = self.stream.readline()
                    self.mode = "line"
                    log("分帧方式: line")
                    return json.loads((head + rest).decode("utf-8", "replace").strip())
            # 前 4 字节不像长度，按行处理
            rest = self.stream.readline()
            self.mode = "line"
            log("分帧方式: line")
            text = (head + rest).decode("utf-8", "replace").strip()
            return json.loads(text) if text else None

        except EOFError:
            return None
        except json.JSONDecodeError as e:
            log(f"报文解析失败: {e}")
            return None

    def _read_length_frame(self) -> dict | None:
        head = self._read_exact(4)
        n = struct.unpack("<I", head)[0]
        if not (0 < n < MAX_FRAME):
            raise json.JSONDecodeError(f"非法帧长度 {n}", "", 0)
        return json.loads(self._read_exact(n))

    def write(self, obj: dict) -> None:
        body = json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        out = sys.stdout.buffer
        if self.mode == "length":
            out.write(struct.pack("<I", len(body)))
            out.write(body)
        else:
            out.write(body + b"\n")
        out.flush()


# ---------------------------------------------------------------- 工具实现

class KB:
    def __init__(self, db_path: str):
        self.db_path = db_path
        self._check()

    def _check(self) -> None:
        if not Path(self.db_path).exists():
            raise FileNotFoundError(
                f"知识库不存在: {self.db_path}\n"
                f"先运行：python ingest.py --src ./data/docs --db ./data/kbdb"
            )

    def _connect(self):
        import lancedb
        return lancedb.connect(self.db_path)

    def search(self, query: str, k: int = 5) -> dict:
        import contextlib
        import query as qa
        db = self._connect()
        # query.py 是给命令行用的，内部有 print（"检索耗时 …"）。
        # 在 MCP 模式下这些输出必须进 stderr，否则会插进 JSON-RPC 报文流，
        # 客户端解析到非 JSON 行会直接断开。
        with contextlib.redirect_stdout(sys.stderr):
            chunks = qa.search(db, query, k)
        return {
            "query": query,
            "count": len(chunks),
            "hits": [{
                "rank": i,
                "source": c.get("source", ""),
                "breadcrumb": c.get("breadcrumb", ""),
                "kind": c.get("kind", "text"),
                "score": round(c.get("_rrf", 0.0), 5),
                "text": c.get("text", ""),
            } for i, c in enumerate(chunks, 1)],
        }

    def ask(self, query: str, k: int = 5) -> dict:
        import contextlib
        import query as qa
        db = self._connect()
        with contextlib.redirect_stdout(sys.stderr):
            chunks = qa.search(db, query, k)
            if not chunks:
                return {"query": query, "answer": "知识库中没有检索到相关内容。", "sources": []}
            prompt = qa.build_prompt(query, chunks)
            answer, stats = qa.generate(prompt)
        return {
            "query": query,
            "answer": answer,
            "sources": [{
                "rank": i,
                "breadcrumb": c.get("breadcrumb", ""),
                "kind": c.get("kind", "text"),
            } for i, c in enumerate(chunks, 1)],
            "stats": {"tokens": stats.get("tokens"), "tps": round(stats.get("tps", 0), 1)},
        }

    def stats(self) -> dict:
        table = self._connect().open_table("kb")
        try:
            rows = table.to_arrow().to_pylist()
        except Exception:
            rows = table.search().limit(100000).to_list()

        docs: dict[str, int] = {}
        kinds: dict[str, int] = {}
        for r in rows:
            s = r.get("source", "?")
            docs[s] = docs.get(s, 0) + 1
            k = r.get("kind", "text")
            kinds[k] = kinds.get(k, 0) + 1
        return {
            "chunks": len(rows),
            "documents": len(docs),
            "sources": docs,
            "kinds": kinds,
            "tokens": sum(r.get("tokens", 0) or 0 for r in rows),
            "db_path": self.db_path,
        }


# ---------------------------------------------------------------- MCP 方法

TOOLS = [
    {
        "name": "kb_search",
        "description": (
            "在本地安全知识库中检索相关文档片段。使用向量检索与 BM25 关键词检索"
            "混合召回，适合查找具体的配置项、基线值、处置步骤。"
            "返回的每条结果带 breadcrumb 标明来源位置，便于引用。"
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "检索关键词或自然语言问题"},
                "k": {"type": "integer", "description": "返回条数，默认 5，最大 20",
                      "minimum": 1, "maximum": 20},
            },
            "required": ["query"],
        },
    },
    {
        "name": "kb_ask",
        "description": (
            "向知识库提问并生成带引用标注的回答。内部先检索再让本地模型基于片段作答，"
            "资料中没有的内容会明确说明而不是编造。适合需要直接结论的场景。"
        ),
        "inputSchema": {
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "问题"},
                "k": {"type": "integer", "description": "检索条数，默认 5",
                      "minimum": 1, "maximum": 20},
            },
            "required": ["query"],
        },
    },
    {
        "name": "kb_stats",
        "description": "查看知识库规模：收录了多少文档、多少个片段、总 token 数。用于判断库里有没有相关内容。",
        "inputSchema": {"type": "object", "properties": {}},
    },
]


class Server:
    def __init__(self, kb: KB):
        self.kb = kb

    def handle(self, req: dict) -> dict | None:
        method = req.get("method")
        rid = req.get("id")
        params = req.get("params") or {}

        # 通知类消息没有 id，不需要回复
        if rid is None and method and method.startswith("notifications/"):
            return None

        try:
            if method == "initialize":
                return self._ok(rid, {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {"tools": {"listChanged": False}},
                    "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
                })

            if method == "tools/list":
                return self._ok(rid, {"tools": TOOLS})

            if method == "tools/call":
                return self._ok(rid, self._call_tool(params))

            if method == "ping":
                return self._ok(rid, {})

            return self._err(rid, -32601, f"未实现的方法: {method}")

        except Exception as e:
            log(f"{method} 异常: {e}\n{traceback.format_exc()}")
            return self._err(rid, -32603, f"{type(e).__name__}: {e}")

    def _call_tool(self, params: dict) -> dict:
        name = params.get("name")
        args = params.get("arguments") or {}

        if name == "kb_stats":
            data = self.kb.stats()
            return self._text(json.dumps(data, ensure_ascii=False, indent=2))

        if name in ("kb_search", "kb_ask"):
            q = str(args.get("query", "")).strip()
            if not q:
                return self._text("错误：query 不能为空", is_error=True)
            try:
                k = int(args.get("k", 5))
            except (TypeError, ValueError):
                k = 5
            k = max(1, min(k, 20))

            if name == "kb_search":
                data = self.kb.search(q, k)
                if not data["hits"]:
                    return self._text(f"知识库中未检索到与「{q}」相关的内容。")
                lines = [f"检索「{q}」命中 {data['count']} 条："]
                for h in data["hits"]:
                    lines.append(
                        f"\n[{h['rank']}] {h['breadcrumb'] or h['source']}"
                        f"（{h['kind']}，score {h['score']}）\n{h['text']}"
                    )
                return self._text("\n".join(lines))

            data = self.kb.ask(q, k)
            lines = [data["answer"]]
            if data.get("sources"):
                lines.append("\n来源：")
                for s in data["sources"]:
                    lines.append(f"  [{s['rank']}] {s['breadcrumb']}")
            return self._text("\n".join(lines))

        return self._text(f"未知工具: {name}", is_error=True)

    @staticmethod
    def _text(text: str, is_error: bool = False) -> dict:
        out = {"content": [{"type": "text", "text": text}]}
        if is_error:
            out["isError"] = True
        return out

    @staticmethod
    def _ok(rid, result: Any) -> dict:
        return {"jsonrpc": "2.0", "id": rid, "result": result}

    @staticmethod
    def _err(rid, code: int, message: str) -> dict:
        return {"jsonrpc": "2.0", "id": rid, "error": {"code": code, "message": message}}


# ---------------------------------------------------------------- 自检

def selftest(kb: KB) -> int:
    """不接客户端，直接跑一遍工具逻辑，确认底层链路通。"""
    print("=" * 62)
    print("MCP 桥接自检")
    print("=" * 62)

    srv = Server(kb)

    print("\n1. initialize")
    r = srv.handle({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
    print("   ", json.dumps(r["result"]["serverInfo"], ensure_ascii=False))

    print("\n2. tools/list")
    r = srv.handle({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
    for t in r["result"]["tools"]:
        print(f"    - {t['name']}: {t['description'][:50]}...")

    print("\n3. tools/call kb_stats")
    r = srv.handle({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {"name": "kb_stats", "arguments": {}}})
    print("   ", r["result"]["content"][0]["text"].replace("\n", " ")[:160])

    print("\n4. tools/call kb_search")
    r = srv.handle({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                    "params": {"name": "kb_search",
                               "arguments": {"query": "口令长度", "k": 2}}})
    txt = r["result"]["content"][0]["text"]
    print("   ", txt[:200].replace("\n", " | "))

    print("\n5. tools/call kb_ask")
    r = srv.handle({"jsonrpc": "2.0", "id": 5, "method": "tools/call",
                    "params": {"name": "kb_ask",
                               "arguments": {"query": "日志留存多久", "k": 3}}})
    txt = r["result"]["content"][0]["text"]
    print("   ", txt[:220].replace("\n", " | "))

    print("\n6. 错误处理")
    r = srv.handle({"jsonrpc": "2.0", "id": 6, "method": "tools/call",
                    "params": {"name": "kb_search", "arguments": {"query": ""}}})
    print("   ", r["result"]["content"][0].get("text", "")[:60],
          "isError=", r["result"].get("isError"))

    print("\n7. 未知方法")
    r = srv.handle({"jsonrpc": "2.0", "id": 7, "method": "nope"})
    print("   ", r["error"])

    print("\n全部通过。")
    return 0


# ---------------------------------------------------------------- 入口

def main() -> int:
    ap = argparse.ArgumentParser(description="知识库 MCP 桥接")
    ap.add_argument("--db", default=DB_DEFAULT, help="LanceDB 目录")
    ap.add_argument("--framing", choices=["auto", "line", "length"], default="auto")
    ap.add_argument("--selftest", action="store_true", help="本地自检，不读 stdin")
    args = ap.parse_args()

    try:
        kb = KB(args.db)
    except Exception as e:
        log(f"初始化失败: {e}")
        return 1

    if args.selftest:
        return selftest(kb)

    framer = Framer(sys.stdin.buffer, args.framing)
    srv = Server(kb)
    log(f"就绪 · db={args.db} · framing={args.framing}")

    while True:
        req = framer.read()
        if req is None:
            break
        resp = srv.handle(req)
        if resp is not None:
            framer.write(resp)

    log("stdin 关闭，退出")
    return 0


if __name__ == "__main__":
    sys.exit(main())
