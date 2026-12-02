#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
文档预览服务

    python preview.py --src D:/kb/docs --port 8848

浏览器打开 http://127.0.0.1:8848 即可查看解析结果。

设计要点
--------
1. 只用标准库 http.server。安全比赛的演示机往往是内网或断网环境，
   装不了 Flask / FastAPI，也不该为了一个预览界面拖进一堆依赖。
   ThreadingHTTPServer 足够应付本地单人访问。

2. 解析结果按 (路径, mtime, size) 缓存。Word 解析是 CPU 密集的，
   一个几十页的文档要几百毫秒，每次请求重新解析会让翻页卡到没法用。
   用 mtime 而不是内容 hash，因为预览场景下改文件的概率远高于
   哈希碰撞的概率，前者每次请求都要读全文件，代价更大。

3. 路径参数一律做「解析后是否仍在根目录内」的校验。
   浏览器传上来的 path 可以是 ../../../../etc/passwd，
   只做字符串黑名单过滤是拦不住的，必须用 resolve 后的真实路径比对。

4. 前端拿的是服务端渲染好的 HTML 片段而不是原始 blocks。
   这样样式和结构只维护一处（exporter.render_blocks_html），
   前端只负责外壳和交互，不会出现两边渲染逻辑漂移。

用法
----
    python preview.py --src ./docs                  # 默认 127.0.0.1:8848
    python preview.py --src ./docs --host 0.0.0.0   # 局域网演示
    python preview.py --src ./docs --port 9000
"""

from __future__ import annotations

import argparse
import json
import mimetypes
import os
import re
import sys
import threading
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from exporter import render_blocks_html
from word_reader import (
    BLOCK_HEADING,
    BLOCK_PARAGRAPH,
    Block,
    ParsedDoc,
    parse_document,
)

try:
    from ingest import parse_markdown
except Exception:      # ingest 改动或依赖缺失时不影响预览
    parse_markdown = None

try:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
except Exception:
    pass

WORD_EXTS = (".doc", ".docx")
MD_EXTS = (".md", ".markdown")
ALL_EXTS = WORD_EXTS + MD_EXTS

MAX_PREVIEW_BYTES = 40 * 1024 * 1024   # 超过 40 MB 的文件跳过，防止把内存吃穿


# ---------------------------------------------------------------- Markdown 轻量解析

def parse_md_to_doc(path: Path) -> ParsedDoc:
    """把 .md 包装成 ParsedDoc，让预览界面不必为两种格式写两套渲染。

    ingest.parse_markdown 已经实现了标题/表格/代码块的结构识别，
    复用它可以保证「预览看到的切分依据」和「实际入库的切分依据」一致。
    """
    raw = path.read_text(encoding="utf-8", errors="replace")
    doc = ParsedDoc(source=str(path), title=path.stem, converter="markdown")

    if parse_markdown is None:
        doc.blocks.append(Block(BLOCK_PARAGRAPH, raw))
        return doc

    for sec in parse_markdown(raw):
        if sec.title:
            doc.blocks.append(Block(BLOCK_HEADING, sec.title, level=max(1, sec.level)))
        for kind, body in sec.blocks:
            if kind == "table":
                doc.blocks.append(Block("table", body))
            elif kind == "code":
                doc.blocks.append(Block("code", body))
            else:
                doc.blocks.append(Block(BLOCK_PARAGRAPH, body))
    return doc


# ---------------------------------------------------------------- 解析缓存

class DocStore:
    """按 mtime + size 缓存解析结果。线程安全，供多线程 HTTP 服务共享。"""

    def __init__(self, root: Path, assets_root: Path | None):
        self.root = root.resolve()
        self.assets_root = assets_root
        self._cache: dict[str, tuple[float, int, ParsedDoc]] = {}
        self._lock = threading.Lock()

    def list_files(self) -> list[Path]:
        out: list[Path] = []
        for p in self.root.rglob("*"):
            if p.is_file() and p.suffix.lower() in ALL_EXTS:
                if p.name.startswith("~$"):     # Word 临时锁文件
                    continue
                out.append(p)
        return sorted(out, key=lambda x: x.name.lower())

    def _abs(self, rel: str) -> Path | None:
        """把相对路径解析成绝对路径，并确认它没跑出根目录。"""
        try:
            candidate = (self.root / rel.lstrip("/\\")).resolve()
        except (OSError, ValueError):
            return None
        try:
            candidate.relative_to(self.root)
        except ValueError:
            return None        # 越界，直接拒绝
        return candidate

    def get(self, rel: str) -> ParsedDoc:
        path = self._abs(rel)
        if path is None:
            raise PermissionError("路径越界")
        if not path.exists():
            raise FileNotFoundError(rel)

        st = path.stat()
        if st.st_size > MAX_PREVIEW_BYTES:
            raise ValueError(f"文件过大（{st.st_size / 1024 / 1024:.1f} MB），预览已跳过")

        with self._lock:
            hit = self._cache.get(rel)
            if hit and hit[0] == st.st_mtime and hit[1] == st.st_size:
                return hit[2]

        suffix = path.suffix.lower()
        if suffix in MD_EXTS:
            doc = parse_md_to_doc(path)
        else:
            assets = None
            if self.assets_root is not None:
                assets = self.assets_root / path.stem
            doc = parse_document(path, assets_dir=assets)

        with self._lock:
            self._cache[rel] = (st.st_mtime, st.st_size, doc)
        return doc

    def outline(self, doc: ParsedDoc) -> list[dict]:
        """抽取标题树，给左侧目录用。"""
        items = []
        for b in doc.blocks:
            if b.kind == BLOCK_HEADING:
                items.append({"text": b.text, "level": b.level})
        return items


# ---------------------------------------------------------------- 问答引擎

class QAEngine:
    """把「检索 + 生成」包成 Web 可调用的单元。

    直接复用 query.py 里已经实测过的 search / build_prompt / generate，
    不在这里重写一遍检索逻辑——否则命令行和界面的召回行为会悄悄分叉，
    出了问题不知道该信哪个。

    LanceDB 的连接对象不是线程安全的，而 HTTP 服务是多线程的，
    所以查询和统计都要过同一把锁。
    """

    def __init__(self, db_path: str | Path):
        self.db_path = str(db_path)
        self._db = None
        self._lock = threading.Lock()

    @property
    def available(self) -> bool:
        try:
            import lancedb  # noqa: F401
            import query      # noqa: F401
            return True
        except Exception:
            return False

    @property
    def db(self):
        if self._db is None:
            import lancedb
            self._db = lancedb.connect(self.db_path)
        return self._db

    def ask(self, question: str, k: int = 5) -> dict:
        import query as qa

        with self._lock:
            chunks = qa.search(self.db, question, k)

        sources = [{
            "rank": i,
            "source": c.get("source", "?"),
            "breadcrumb": c.get("breadcrumb", ""),
            "kind": c.get("kind", "text"),
            "text": c.get("text", ""),
            "score": round(c.get("_rrf", 0.0), 5),
        } for i, c in enumerate(chunks, 1)]

        if not chunks:
            return {"answer": "知识库中没有检索到相关内容。",
                    "sources": [], "stats": {}}

        prompt = qa.build_prompt(question, chunks)
        answer, stats = qa.generate(prompt)

        return {
            "answer": answer,
            "sources": sources,
            "stats": {
                "tokens": stats["tokens"],
                "tps": round(stats["tps"], 1),
                "wall": round(stats["wall"], 2),
            },
        }

    def stats(self) -> dict:
        with self._lock:
            table = self.db.open_table("kb")
            try:
                rows = table.to_arrow().to_pylist()
            except Exception:
                rows = table.search().limit(100000).to_list()

        by_source: dict[str, int] = {}
        kinds: dict[str, int] = {}
        for r in rows:
            by_source[r.get("source", "?")] = by_source.get(r.get("source", "?"), 0) + 1
            kinds[r.get("kind", "text")] = kinds.get(r.get("kind", "text"), 0) + 1

        return {
            "chunks": len(rows),
            "documents": len(by_source),
            "sources": by_source,
            "kinds": kinds,
            "tokens": sum(r.get("tokens", 0) or 0 for r in rows),
        }


# ---------------------------------------------------------------- HTTP 服务

class Handler(BaseHTTPRequestHandler):
    store: DocStore
    web_dir: Path

    server_version = "KBPreview/1.0"

    # ---- 基础响应 ----

    def _send(self, code: int, body: bytes, ctype: str,
              extra: dict[str, str] | None = None) -> None:
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def _json(self, obj, code: int = 200) -> None:
        self._send(code, json.dumps(obj, ensure_ascii=False).encode("utf-8"),
                   "application/json; charset=utf-8")

    def _error(self, code: int, msg: str) -> None:
        self._json({"error": msg}, code)

    # ---- 路由 ----

    def do_GET(self) -> None:
        parsed = urllib.parse.urlparse(self.path)
        route = parsed.path
        qs = urllib.parse.parse_qs(parsed.query)

        try:
            if route == "/":
                return self._serve_static("index.html")
            if route == "/api/docs":
                return self._api_docs()
            if route == "/api/doc":
                return self._api_doc(qs.get("rel", [""])[0])
            if route == "/api/search":
                return self._api_search(qs.get("q", [""])[0])
            if route == "/api/kb-stats":
                if self.qa is None or not self.qa.available:
                    return self._error(503, "问答未启用")
                return self._json(self.qa.stats())
            if route.startswith("/assets/"):
                return self._serve_asset(route[len("/assets/"):])
            return self._error(404, "not found")
        except PermissionError as e:
            self._error(403, str(e))
        except FileNotFoundError as e:
            self._error(404, f"文件不存在: {e}")
        except Exception as e:
            self._error(500, f"{type(e).__name__}: {e}")

    def do_HEAD(self) -> None:
        self.do_GET()

    def do_POST(self) -> None:
        """问答接口。POST body 是 JSON，避免问题里的中文和特殊字符塞进 URL。"""
        parsed = urllib.parse.urlparse(self.path)

        if parsed.path != "/api/ask":
            return self._error(404, "not found")

        if self.qa is None or not self.qa.available:
            return self._error(503, "问答未启用：需要 lancedb 与 query.py")

        try:
            length = int(self.headers.get("Content-Length") or 0)
            raw = self.rfile.read(length) if length else b"{}"
            payload = json.loads(raw.decode("utf-8"))
        except Exception as e:
            return self._error(400, f"请求体解析失败: {e}")

        question = str(payload.get("question", "")).strip()
        if not question:
            return self._error(400, "缺少 question")

        k = payload.get("k", 5)
        try:
            k = max(1, min(int(k), 20))
        except (TypeError, ValueError):
            k = 5

        try:
            result = self.qa.ask(question, k)
        except Exception as e:
            return self._error(500, f"{type(e).__name__}: {e}")

        result["question"] = question
        self._json(result)

    # ---- 静态资源 ----

    def _serve_static(self, name: str) -> None:
        f = (self.web_dir / name).resolve()
        try:
            f.relative_to(self.web_dir.resolve())
        except ValueError:
            return self._error(403, "forbidden")
        if not f.exists():
            return self._error(404, "not found")

        ctype = mimetypes.guess_type(str(f))[0] or "application/octet-stream"
        if ctype.startswith("text/") or ctype in ("application/javascript",
                                                   "application/json"):
            ctype += "; charset=utf-8"
        self._send(200, f.read_bytes(), ctype)

    def _serve_asset(self, rel: str) -> None:
        """图片等资源。只允许访问 assets 根目录内的文件。"""
        if self.store.assets_root is None:
            return self._error(404, "assets disabled")

        # urlparse 不会解码 path，中文目录名传进来是 %E5%AE%89... 形式，
        # 必须显式 unquote，否则拼出来的路径必然不存在。
        rel = urllib.parse.unquote(rel)

        root = self.store.assets_root.resolve()
        try:
            target = (root / rel.lstrip("/\\")).resolve()
            target.relative_to(root)
        except (ValueError, OSError):
            return self._error(403, "forbidden")
        if not target.exists():
            return self._error(404, "not found")

        ctype = mimetypes.guess_type(str(target))[0] or "application/octet-stream"
        self._send(200, target.read_bytes(), ctype)

    # ---- 业务接口 ----

    def _api_docs(self) -> None:
        items = []
        for p in self.store.list_files():
            rel = p.relative_to(self.store.root).as_posix()
            entry = {
                "rel": rel,
                "name": p.name,
                "ext": p.suffix.lower(),
                "size": p.stat().st_size,
            }
            # 列表页要展示统计，但没解析过的文档不强求解析（可能很慢）
            cached = self.store._cache.get(rel)
            if cached:
                s = cached[2].summary()
                entry.update({
                    "title": s["title"],
                    "headings": s["headings"],
                    "tables": s["tables"],
                    "images": s["images"],
                    "warnings": s["warnings"],
                    "parsed": True,
                })
            else:
                entry["parsed"] = False
            items.append(entry)
        self._json({"root": str(self.store.root), "count": len(items), "items": items})

    def _api_doc(self, rel: str) -> None:
        if not rel:
            return self._error(400, "缺少 rel 参数")

        doc = self.store.get(rel)
        # 图片挂在服务端的 /assets/ 路径下，由服务端统一定向前缀
        body = render_blocks_html(doc, asset_prefix="/assets/")

        self._json({
            "rel": rel,
            "title": doc.title,
            "converter": doc.converter,
            "markdown": doc.to_markdown(),
            "html": body,
            "outline": self.store.outline(doc),
            "warnings": doc.warnings,
            "summary": doc.summary(),
        })

    def _api_search(self, q: str) -> None:
        """朴素全文检索：直接在 Markdown 里做不区分大小写的匹配。

        预览场景的数据量在几十份文档量级，上倒排索引属于过度设计。
        真正影响召回质量的是切分和 embedding，不是这里的字符串匹配。
        """
        q = (q or "").strip()
        if not q:
            return self._json({"q": "", "hits": []})

        needle = q.lower()
        hits = []
        for p in self.store.list_files():
            rel = p.relative_to(self.store.root).as_posix()
            try:
                doc = self.store.get(rel)
            except Exception:
                continue
            md = doc.to_markdown()
            low = md.lower()
            idx = low.find(needle)
            if idx < 0:
                continue
            start = max(0, idx - 60)
            snippet = md[start:idx + len(q) + 120].replace("\n", " ")
            hits.append({
                "rel": rel,
                "title": doc.title,
                "count": low.count(needle),
                "snippet": snippet,
            })
        hits.sort(key=lambda x: -x["count"])
        self._json({"q": q, "hits": hits[:50]})

    # ---- 日志：只记错误，避免刷屏 ----

    def log_message(self, fmt: str, *args) -> None:
        if args and str(args[1]).startswith(("4", "5")):
            sys.stderr.write("[%s] %s\n" % (self.log_date_time_string(), fmt % args))


# ---------------------------------------------------------------- 入口

def main() -> int:
    ap = argparse.ArgumentParser(description="Word/Markdown 知识库预览服务")
    ap.add_argument("--src", required=True, help="文档目录")
    ap.add_argument("--port", type=int, default=8848)
    ap.add_argument("--host", default="127.0.0.1",
                    help="默认只监听本机；局域网演示用 0.0.0.0")
    ap.add_argument("--assets", default=None,
                    help="图片目录（默认 <src>/../assets，没有则不加载图片）")
    ap.add_argument("--db", default=None,
                    help="LanceDB 目录；给出则启用问答界面，不给出只有文档预览")
    ap.add_argument("--open", action="store_true",
                    help="启动后自动打开浏览器")
    args = ap.parse_args()

    root = Path(args.src).expanduser().resolve()
    if not root.is_dir():
        print(f"[错误] 目录不存在: {root}")
        return 1

    if args.assets is None:
        guess = root.parent / "assets"
        assets_root = guess if guess.is_dir() else None
    elif str(args.assets).strip() == "":
        assets_root = None
    else:
        assets_root = Path(args.assets).expanduser().resolve()

    web_dir = Path(__file__).parent / "ui"
    if not (web_dir / "index.html").exists():
        print(f"[错误] 找不到前端文件: {web_dir / 'index.html'}")
        return 1

    Handler.store = DocStore(root, assets_root)
    Handler.web_dir = web_dir

    # 问答只在给了 --db 且依赖齐全时启用；否则退化为纯文档预览，
    # 不要因为缺 lancedb 就整个页面起不来
    qa_engine = None
    qa_note = "未启用（加 --db <LanceDB目录> 开启）"
    if args.db:
        engine = QAEngine(Path(args.db).expanduser().resolve())
        if engine.available:
            qa_engine = engine
            qa_note = f"已启用 → {engine.db_path}"
        else:
            qa_note = "依赖缺失（需要 lancedb 与 query.py）"
    Handler.qa = qa_engine

    db_info = qa_note

    files = Handler.store.list_files()
    print("=" * 60)
    print(f"  文档目录 : {root}")
    print(f"  图片目录 : {assets_root or '（未启用）'}")
    print(f"  问答功能 : {db_info}")
    print(f"  文档数量 : {len(files)}")
    for p in files[:8]:
        print(f"    - {p.name}")
    if len(files) > 8:
        print(f"    ... 另有 {len(files) - 8} 个")
    print("=" * 60)
    print(f"  打开浏览器访问: http://{args.host}:{args.port}")
    print("  Ctrl+C 停止")
    print("=" * 60)

    srv = ThreadingHTTPServer((args.host, args.port), Handler)

    # 服务就绪后再开浏览器：直接 start 会因为端口还没监听而报错
    if args.open:
        import webbrowser
        url = f"http://{'127.0.0.1' if args.host in ('0.0.0.0', '') else args.host}:{args.port}"
        threading.Timer(1.5, lambda: webbrowser.open(url)).start()

    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print("\n已停止")
    finally:
        srv.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
