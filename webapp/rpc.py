#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
RPC 方法实现

前端用 JSON-RPC 2.0 调用，方法名和字段跟 Rust 内核保持一致
（见 src/server/mod.rs::dispatch），这样 app.js 不需要为网页版做任何分支。

已实现的方法
------------
  initialize        握手
  config.get/set    配置读写
  session.*         会话列表 / 新建 / 恢复 / 删除 / 分叉
  chat.send/stop    发送消息、中止
  ctx.inspect       上下文统计
  provider.models   列出本地模型
  plugin.list       读 plugins/*/plugin.json 汇总
  workspace.*       工作区列表
  kb.search/kb.stats 知识库（可选，未启用时返回空）

尚未实现的方法一律返回空对象而不是报错：前端对每个返回值都做了兜底，
报错反而会在界面上弹一堆红字。真正的「不支持」由前端的按钮禁用状态表达。
"""

from __future__ import annotations

import json
import re
import sys
import threading
import time
import traceback
from pathlib import Path
from typing import Any

from . import config as cfgmod
from . import store
from .events import bus
from .llm import Ollama, OllamaError

ROOT = Path(__file__).resolve().parent.parent
PLUGINS_DIR = ROOT / "plugins"

# 正在运行的对话：run_id -> 是否已请求停止
_runs: dict[str, threading.Event] = {}
_runs_lock = threading.Lock()


# ---------------------------------------------------------------- 工具

def _client() -> Ollama:
    cfg = cfgmod.load()
    return Ollama(cfg["base_url"])


def _sys_message(cfg: dict) -> dict:
    return {"role": "system", "content": cfg.get("system_prompt", "")}


def _history(sid: str, limit: int = 40) -> list[dict]:
    """把事件流还原成 messages。只取最近的若干条，避免上下文爆掉。"""
    out: list[dict] = []
    for e in store.read_events(sid)[-limit:]:
        k = e.get("kind")
        text = e.get("payload", {}).get("text", "")
        if not text:
            continue
        if k == "user.message":
            out.append({"role": "user", "content": text})
        elif k == "model.message":
            out.append({"role": "assistant", "content": text})
    return out


# ---------------------------------------------------------------- 对话

def _run_chat(sid: str, run_id: str, think: bool = False) -> None:
    """后台线程：调模型，把结果作为事件推出去。

    逐字推送走 model.chunk 事件：第一条 chunk 到达时前端把等待气泡
    换成正式消息框，之后每条 chunk 增量追加，不用等全部生成完。
    完整回答仍然作为 model.message 落库——刷新页面回放会话时靠它，
    前端对这条事件的渲染做了去重（已在流式中的消息只做定稿）。
    思考过程（thinking）只推送展示，不入会话日志。
    """
    cfg = cfgmod.load()
    stop_flag = _runs.get(run_id)

    try:
        sys_msg = _sys_message(cfg)
        hist = _history(sid)

        # 知识库开启时，把与当前问题相关的片段并入 system 上下文。
        # 必须合进第一条 system 而不是新加一条：多数模型只认最前面那条 system，
        # 排在后面的会被忽略，表现就是「检索到了但回答不用」。
        if cfg.get("kb_enabled"):
            last_user = ""
            for m in reversed(hist):
                if m.get("role") == "user":
                    last_user = m.get("content", "")
                    break
            if last_user:
                # 元问题路由：「库里有哪些文件」这类问题问的是全库清单，
                # 语义检索只返回 top-k 片段，模型会把 3 个片段当成库的全部
                # 来回答（还把片段里的网盘链接、图片名一起搬出来）。
                # 检测到元问题时直接注入真实文档清单，跳过语义检索。
                if _META_Q_RE.search(last_user):
                    listing = _kb_doc_list(cfg)
                    if listing:
                        sys_msg["content"] += (
                            "\n\n用户想了解知识库包含哪些文件。下面是知识库的完整"
                            "文档清单（名称与片段数）。回答清单类问题时必须完全以此"
                            "为准：只列举清单里存在的文件，可以归类概括，但不得虚构"
                            "清单之外的任何文件名、图片、文件夹或下载链接；清单没覆盖"
                            "的内容就明确说没有。\n\n" + listing)
                        hits = []
                    else:
                        hits = _kb_retrieve(last_user, cfg, 3)
                else:
                    hits = _kb_retrieve(last_user, cfg, 3)
                if hits:
                    blocks = []
                    for i, h in enumerate(hits, 1):
                        src = h.get("breadcrumb") or h.get("source", "")
                        blocks.append(f"[{i}] {src}\n{h.get('text', '')}")
                    sys_msg["content"] += (
                        "\n\n以下是本地知识库中与当前问题相关的资料。"
                        "请优先依据这些资料回答，并在引用处标注 [编号]；"
                        "资料未覆盖的部分才使用你自己的知识，并明确说明是补充。\n\n"
                        + "\n\n".join(blocks))

        messages = [sys_msg] + hist
        parts: list[str] = []
        stats = {"tokens": 0, "tps": 0.0}
        streamed = False

        t0 = time.time()
        for piece in _client().chat_stream(
                cfg["model"], messages, float(cfg.get("temperature", 0.7)),
                think=think):
            if stop_flag is not None and stop_flag.is_set():
                break
            if piece.get("thinking"):
                # 只在用户明确开启思考时才推送。Ollama 对 Qwen3 这类混合
                # 思考模型可能在 think=false 时仍漏出 thinking 字段——
                # 不拦住的话，没开开关的界面也会显示「思考中」块。
                if think:
                    bus.publish({"kind": "model.chunk",
                                 "payload": {"run": run_id, "thinking": piece["thinking"]}})
            if piece["delta"]:
                parts.append(piece["delta"])
                bus.publish({"kind": "model.chunk",
                             "payload": {"run": run_id, "delta": piece["delta"]}})
                streamed = True
            if piece["done"]:
                stats["tokens"] = piece.get("eval_count", 0)
                dur = (piece.get("eval_duration") or 0) / 1e9
                if dur > 0:
                    stats["tps"] = round(stats["tokens"] / dur, 1)
                break

        text = "".join(parts).strip()
        if text:
            store.append(sid, "model.message", {"text": text})
            bus.publish({"kind": "model.message",
                         "payload": {"text": text, "streamed": streamed}})
            bus.publish({"kind": "chat.finished",
                         "payload": {"run": run_id, "status": "done",
                                     "tokens": stats["tokens"],
                                     "tps": stats["tps"],
                                     "seconds": round(time.time() - t0, 2)}})
        else:
            bus.publish({"kind": "chat.finished",
                         "payload": {"run": run_id, "status": "empty"}})

    except OllamaError as e:
        bus.publish({"kind": "tool.error",
                     "payload": {"name": "llm", "error": str(e)}})
        bus.publish({"kind": "chat.finished",
                     "payload": {"run": run_id, "status": "error"}})
    except Exception as e:
        traceback.print_exc()
        bus.publish({"kind": "tool.error",
                     "payload": {"name": "llm", "error": f"{type(e).__name__}: {e}"}})
        bus.publish({"kind": "chat.finished",
                     "payload": {"run": run_id, "status": "error"}})
    finally:
        with _runs_lock:
            _runs.pop(run_id, None)


# ---------------------------------------------------------------- 插件

def _read_plugins() -> list[dict]:
    """扫描 plugins/*/plugin.json。这些是声明清单，反映「有哪些能力」，
    不代表进程真的在跑——网页版没有插件运行时，只做展示。"""
    out: list[dict] = []
    if not PLUGINS_DIR.is_dir():
        return out
    for d in sorted(PLUGINS_DIR.iterdir()):
        pj = d / "plugin.json"
        if not pj.is_file():
            continue
        try:
            data = json.loads(pj.read_text(encoding="utf-8"))
            m = data.get("manifest", {})
            out.append({
                "name": m.get("name", d.name),
                "version": m.get("version", ""),
                "enabled": m.get("name") in ("kb", "provider-ollama"),
                "category": m.get("category", ""),
                "capabilities": m.get("capabilities", []),
            })
        except Exception:
            continue
    return out


# ---------------------------------------------------------------- 分发

def dispatch(method: str, params: dict[str, Any]) -> Any:
    cfg = cfgmod.load()

    # ---- 握手 ----
    if method == "initialize":
        cli = _client()
        return {
            "ok": True,
            "runtime": "webapp",
            "ollama": cli.alive(),
            "version": "v1.1.1-Web-SuperKB-SP",
        }

    # ---- 配置 ----
    if method == "config.get":
        return cfgmod.public_view(cfg)

    if method == "config.set":
        return cfgmod.public_view(cfgmod.save(params or {}))

    # ---- 模型 ----
    if method == "provider.models":
        return {"models": _client().models()}

    # ---- 会话 ----
    if method == "session.list":
        return {"sessions": store.list_sessions()}

    if method == "session.create":
        sid = (params.get("id") or "").strip() or store.next_id()
        ws = params.get("workspace") or "default"
        try:
            meta = store.create(sid, ws)
        except ValueError:
            # id 已存在或非法：让内核换个新 id，而不是让用户重试
            sid = store.next_id()
            meta = store.create(sid, ws)
        return {"id": meta["id"], "workspace": meta["workspace"]}

    if method == "session.resume":
        sid = params.get("session", "")
        return store.resume(sid)

    if method == "session.fork":
        src = params.get("session", "")
        new_id = store.next_id()
        events = store.read_events(src)
        for e in events:
            store.append(new_id, e.get("kind", ""), e.get("payload", {}))
        return {"id": new_id}

    if method == "session.delete":
        store.delete(params.get("session", ""))
        return {"ok": True}

    # ---- 对话 ----
    if method == "chat.send":
        sid = params.get("session", "")
        text = (params.get("text") or "").strip()
        if not text:
            raise ValueError("消息不能为空")

        store.append(sid, "user.message", {"text": text})
        bus.publish({"kind": "user.message", "payload": {"text": text}})

        run_id = f"run-{int(time.time() * 1000)}"
        with _runs_lock:
            _runs[run_id] = threading.Event()

        think = bool(params.get("think"))
        threading.Thread(target=_run_chat, args=(sid, run_id, think),
                         daemon=True).start()
        return {"run": run_id}

    if method == "chat.stop":
        with _runs_lock:
            for flag in _runs.values():
                flag.set()
        return {"ok": True}

    if method == "chat.inject":
        sid = params.get("session", "")
        text = (params.get("text") or "").strip()
        if text:
            store.append(sid, "user.message", {"text": text, "source": "steer"})
            bus.publish({"kind": "user.message",
                         "payload": {"text": text, "source": "steer"}})
        return {"ok": True}

    # ---- 上下文 ----
    if method == "ctx.inspect":
        sid = params.get("session", "")
        return store.context_stats(sid, int(cfg.get("context_window", 16384)))

    if method == "context.compact":
        # 网页版不做真正的分层压缩，只返回提示。
        # 假装修剪会让用户以为上下文释放了，实际上没有，反而更危险。
        return {"ok": False, "message": "网页版暂不支持上下文压缩"}

    # ---- 插件 ----
    if method == "plugin.list":
        return {"registry": _read_plugins(), "live": []}

    if method == "plugin.settings":
        return {"fields": [], "values": {}}

    # ---- 工作区 ----
    if method == "workspace.list":
        root = Path(cfg.get("workspace_root") or (ROOT / "data" / "workspaces"))
        items = []
        if root.is_dir():
            items = [{"name": d.name, "path": str(d)} for d in sorted(root.iterdir())
                     if d.is_dir()]
        return {"workspaces": [{"name": "default", "path": str(root)}] + items}

    if method == "workspace.create":
        root = Path(cfg.get("workspace_root") or (ROOT / "data" / "workspaces"))
        name = (params.get("name") or "").strip()
        if name:
            (root / name).mkdir(parents=True, exist_ok=True)
        return {"name": name}

    # ---- 知识库 ----
    if method in ("kb.search", "kb.stats", "kb.ask", "kb.docs"):
        return _kb_call(method, params, cfg)

    if method.startswith("kb.libs."):
        return _kb_libs(method, params, cfg)

    if method == "fs.list":
        return _fs_list(params)

    if method == "kb.build":
        return _kb_build(params)

    if method == "kb.build.stop":
        # 入库是进程内线程，没有可强杀的外部进程；标记后由 ingest
        # 自然跑完（增量任务通常几十秒内结束）。
        return {"ok": False, "message": "索引任务在服务内运行，不支持强制停止，请等它完成"}

    if method == "llm.status":
        return _client().probe(cfg.get("model", ""))

    # ---- 未实现 ----
    return {}


def _kb_call(method: str, params: dict, cfg: dict) -> Any:
    """转发到 kb 模块。kb 不在或没入库时返回空结果而不是抛异常，
    否则用户在界面上点一下就会看到红色报错。"""
    empty = {"hits": []} if method == "kb.search" else {
        "chunks": 0, "documents": 0, "sources": {}, "enabled": False}
    try:
        import sys
        kb_dir = ROOT / "kb"
        if not kb_dir.is_dir():
            return empty
        if str(kb_dir) not in sys.path:
            sys.path.insert(0, str(kb_dir))

        import lancedb  # type: ignore

        # 优先用分库配置；没有配置时退回单库 kb_db
        libs = _enabled_libs(cfg)
        if not libs:
            libs = [{"name": "默认", "path": cfg.get("kb_db", "kb/data/kbdb")}]

        import contextlib
        import query as kb_query  # type: ignore

        # 向量模型从配置读取。默认 bge-m3 在 8GB 卡上和 kb-analyst
        # （6GB VRAM）装不下，每次对话要互相同换出换入，白等 6 秒；
        # 换 num_gpu=0 的 bge-m3-cpu（驻内存、不占显存）后两者共存，
        # 检索 3.3s→0.03s，生成首 token 3.7s→0.2s。
        kb_query.EMBED_MODEL = cfg.get("embed_model") or kb_query.EMBED_MODEL

        def _open(lib):
            path = ROOT / lib.get("path", "")
            if not path.exists():
                return None
            try:
                return lancedb.connect(str(path))
            except Exception:
                return None

        # ---- stats / docs：仍然只看第一个可用库，避免把不同库的统计混在一起 ----
        if method in ("kb.stats", "kb.docs"):
            for lib in libs:
                db0 = _open(lib)
                if not db0:
                    continue
                try:
                    t0 = db0.open_table("kb")
                    rows = t0.to_arrow().to_pylist()
                except Exception:
                    continue
                if method == "kb.stats":
                    docs: dict[str, int] = {}
                    for r in rows:
                        sn = r.get("source", "?")
                        docs[sn] = docs.get(sn, 0) + 1
                    return {
                        "chunks": len(rows),
                        "documents": len(docs),
                        "sources": docs,
                        "tokens": sum(r.get("tokens", 0) or 0 for r in rows),
                        "enabled": True,
                        "library": lib.get("name"),
                        "db_path": str(ROOT / lib.get("path", "")),
                    }
                agg: dict[str, dict] = {}
                for r in rows:
                    sn = r.get("source", "?")
                    item = agg.setdefault(sn, {"name": sn, "chunks": 0, "kinds": {}})
                    item["chunks"] += 1
                    kk = r.get("kind", "text")
                    item["kinds"][kk] = item["kinds"].get(kk, 0) + 1
                return {"documents": list(agg.values()), "library": lib.get("name")}
            return empty

        # ---- 检索：遍历所有启用的库，合并后按融合分数取前 k ----
        # 注意：query 检查必须放在 stats/docs 之后。统计接口不带 query，
        # 如果提前返回，kb.stats 会永远只拿到一个空 hits 数组。
        q = (params.get("query") or "").strip()
        if not q:
            return {"hits": [], "enabled": True}
        k = max(1, min(int(params.get("k", 5)), 20))

        merged: list[dict] = []
        used: list[str] = []
        for lib in libs:
            db0 = _open(lib)
            if not db0:
                continue
            try:
                with contextlib.redirect_stdout(sys.stderr):
                    part = kb_query.search(db0, q, k)
            except Exception:
                continue
            if part:
                used.append(lib.get("name", ""))
            for c in part:
                item = dict(c)
                item["_lib"] = lib.get("name", "")
                merged.append(item)

        merged.sort(key=lambda c: c.get("_rrf", 0), reverse=True)
        chunks = merged[:k]

        hits = [{
            "rank": i,
            "text": c.get("text", ""),
            "breadcrumb": c.get("breadcrumb", ""),
            "source": c.get("source", ""),
            "kind": c.get("kind", "text"),
            "score": round(c.get("_rrf", 0.0), 5),
            "library": c.get("_lib", ""),
        } for i, c in enumerate(chunks, 1)]

        if method == "kb.search":
            return {"hits": hits, "enabled": True, "libraries": used}

        # kb.ask：检索 + 生成
        if not chunks:
            return {"answer": "知识库中没有检索到相关内容。", "hits": [], "enabled": True,
                    "libraries": used}

        with contextlib.redirect_stdout(sys.stderr):
            prompt = kb_query.build_prompt(q, chunks)
            answer, _stats = kb_query.generate(prompt)
        return {"answer": answer, "hits": hits, "enabled": True, "libraries": used}

    except Exception:
        return empty



def _kb_retrieve(query: str, cfg: dict, k: int = 3) -> list[dict]:
    """按启用的分类检索，返回带 library 标注的片段。

    对话注入和界面检索走同一条路径，避免两处召回行为不一致。
    """
    libs = _enabled_libs(cfg)
    if not libs:
        return []
    try:
        import contextlib

        # kb/ 下才是 query.py 所在目录。不把这个路径加进 sys.path，
        # 下面的 import query 会直接 ImportError，而 except 一兜就静默返回空，
        # 表现成「开关打开了但回答完全不引用库」——这个坑很隐蔽。
        kb_dir = ROOT / "kb"
        if kb_dir.is_dir() and str(kb_dir) not in sys.path:
            sys.path.insert(0, str(kb_dir))

        import lancedb  # type: ignore
        import query as kb_query  # type: ignore

        # 与 _kb_call 同一份向量模型配置，保证对话注入和界面检索行为一致
        kb_query.EMBED_MODEL = cfg.get("embed_model") or kb_query.EMBED_MODEL
    except Exception:
        return []

    merged: list[dict] = []
    for lib in libs:
        path = ROOT / lib.get("path", "")
        if not path.exists():
            continue
        try:
            db = lancedb.connect(str(path))
            with contextlib.redirect_stdout(sys.stderr):
                part = kb_query.search(db, query, k)
        except Exception:
            continue
        for c in part:
            item = dict(c)
            item["_lib"] = lib.get("name", "")
            merged.append(item)

    merged.sort(key=lambda c: c.get("_rrf", 0), reverse=True)
    return merged[:k]


# ---------------------------------------------------------------- 创建索引

# 正在运行的入库任务：build_id -> True（用于去重 / 停止标记）
_build_procs: dict[str, bool] = {}
_build_lock = threading.Lock()


class _BuildLogStream:
    """把 ingest 的 print 输出逐行转成 SSE 事件。

    ingest 大量使用 print 报告进度（文件解析 / 批次向量化），
    重定向 stdout 是侵入最小的接入方式。
    """

    def __init__(self, build_id: str):
        self.build_id = build_id
        self._buf = ""

    def write(self, s) -> int:
        s = str(s)
        self._buf += s
        while "\n" in self._buf:
            line, self._buf = self._buf.split("\n", 1)
            line = line.strip()
            if line:
                bus.publish({"kind": "kb.build.log",
                             "payload": {"build": self.build_id, "line": line}})
        return len(s)

    def flush(self) -> None:
        pass


def _kb_build_run(build_id: str, src: str, db: str, model: str) -> None:
    """入库线程：直接 import kb/ingest 调 main()。

    不用子进程的原因：实测从 web 服务进程派生 python 子进程会被
    本机安全软件拦截（退出码 5、无任何输出），而 shell / 独立进程
    里同样的 Popen 完全正常。进程内线程绕开了这个问题。
    代价是 ingest 与 web 服务同进程——用 try/except 兜住所有异常，
    ingest 挂了服务还在。
    """
    import contextlib
    kb_dir = str(ROOT / "kb")
    try:
        if kb_dir not in sys.path:
            sys.path.insert(0, kb_dir)
        import ingest as kb_ingest  # type: ignore

        old_argv = sys.argv
        sys.argv = ["ingest.py", "--src", src, "--db", db, "--model", model]
        stream = _BuildLogStream(build_id)
        code = 0
        try:
            with contextlib.redirect_stdout(stream), \
                    contextlib.redirect_stderr(stream):
                ret = kb_ingest.main()
            code = int(ret) if ret else 0
        except SystemExit as e:
            # argparse 参数错误也会走 SystemExit
            code = int(e.code) if e.code else 0
        finally:
            sys.argv = old_argv
        bus.publish({"kind": "kb.build.done",
                     "payload": {"build": build_id, "ok": code == 0,
                                 "code": code}})
    except Exception as e:
        traceback.print_exc()
        bus.publish({"kind": "kb.build.done",
                     "payload": {"build": build_id, "ok": False,
                                 "error": f"{type(e).__name__}: {e}"}})
    finally:
        with _build_lock:
            _build_procs.pop(build_id, None)


def _kb_build(params: dict) -> dict:
    """把源文档目录跑一遍 kb/ingest.py 建索引。"""
    src = (params.get("source") or "").strip()
    db = (params.get("db") or "").strip()
    if not src:
        raise ValueError("源文档目录不能为空")
    src_p = Path(src)
    if not src_p.is_dir():
        raise ValueError(f"源目录不存在：{src}")
    if not db:
        db = str(ROOT / "kb" / "data" / "kbdb")

    # 入库与检索必须用同一个向量模型（语义空间一致），默认跟随配置
    model = (params.get("model") or cfgmod.load().get("embed_model")
             or "bge-m3").strip()
    build_id = f"build-{int(time.time() * 1000)}"
    with _build_lock:
        _build_procs[build_id] = True
    bus.publish({"kind": "kb.build.started",
                 "payload": {"build": build_id, "source": str(src_p),
                             "db": str(db)}})
    threading.Thread(target=_kb_build_run, daemon=True,
                     args=(build_id, str(src_p), str(db), model)).start()
    return {"build": build_id, "source": str(src_p), "db": str(db)}


# ---------------------------------------------------------------- 本机文件浏览

def _fs_list(params: dict) -> Any:
    """列目录。浏览器拿不到本机文件系统，只能由后端代读。

    安全边界：
      - 只接受绝对路径，相对路径一律按项目根解析，避免 .. 穿越
      - 只列目录和常见文档类型，不递归
      - 隐藏系统目录（如 C://Windows）可以进，但不做特殊过滤，
        因为这是本机工具，用户有完全访问权；风险在于把端口暴露到局域网，
        这一点在 README 里已经写明。
    """
    raw = (params.get("path") or "").strip()

    if not raw:
        # 根：列出所有盘符
        drives = []
        for letter in "CDEFGH":
            p = Path(f"{letter}:/")
            if p.exists():
                try:
                    drives.append({"name": f"{letter}:", "path": str(p), "is_dir": True})
                except OSError:
                    pass
        home = Path.home()
        return {
            "path": "",
            "parent": None,
            "entries": ([{"name": "用户目录", "path": str(home), "is_dir": True}]
                        + drives),
            "roots": True,
        }

    target = Path(raw)
    if not target.is_absolute():
        target = ROOT / raw

    try:
        target = target.resolve()
    except (OSError, RuntimeError):
        raise ValueError(f"无法解析路径: {raw}")

    if not target.exists() or not target.is_dir():
        raise ValueError(f"目录不存在: {target}")

    DOC_EXT = {".doc", ".docx", ".md", ".txt", ".pdf", ".csv", ".json"}
    entries = []
    try:
        for child in sorted(target.iterdir(), key=lambda x: (not x.is_dir(), x.name.lower())):
            try:
                if child.is_dir():
                    entries.append({"name": child.name, "path": str(child), "is_dir": True})
                elif child.suffix.lower() in DOC_EXT:
                    entries.append({"name": child.name, "path": str(child), "is_dir": False,
                                    "size": child.stat().st_size})
            except (OSError, PermissionError):
                continue
    except PermissionError:
        raise ValueError(f"没有权限读取: {target}")

    parent = target.parent
    return {
        "path": str(target),
        "parent": None if parent == target else str(parent),
        "entries": entries[:500],
        "roots": False,
    }

# ---------------------------------------------------------------- 知识库分库

def _kb_libs(method: str, params: dict, cfg: dict) -> Any:
    """知识库的增删改查。

    每个库就是一个独立的 LanceDB 目录，可以按业务分（网络安全 / 网络搭建）。
    对话时只查 enabled 的库，这样切类别就等于切换知识范围，
    不需要反复重建索引。
    """
    libs = list(cfg.get("kb_libraries") or [])

    def _shape(items):
        out = []
        for it in items:
            path = ROOT / it.get("path", "")
            exists = path.exists() and (path / "kb.lance").exists()
            chunks = 0
            if exists:
                try:
                    import lancedb
                    chunks = lancedb.connect(str(path)).open_table("kb").count_rows()
                except Exception:
                    chunks = 0
            out.append({
                "name": it.get("name", ""),
                "path": it.get("path", ""),
                "enabled": bool(it.get("enabled")),
                "exists": exists,
                "chunks": chunks,
                "absolute": str(path),
            })
        return out

    if method == "kb.libs.list":
        return {"libraries": _shape(libs)}

    if method == "kb.libs.toggle":
        name = params.get("name", "")
        for it in libs:
            if it.get("name") == name:
                it["enabled"] = bool(params.get("enabled"))
        cfgmod.save({"kb_libraries": libs})
        return {"libraries": _shape(libs)}

    if method == "kb.libs.add":
        name = (params.get("name") or "").strip()
        path = (params.get("path") or "").strip()
        if not name:
            raise ValueError("库名称不能为空")
        if not path:
            raise ValueError("库路径不能为空")
        if any(it.get("name") == name for it in libs):
            raise ValueError(f"已存在同名库：{name}")
        libs.append({"name": name, "path": path, "enabled": True})
        cfgmod.save({"kb_libraries": libs})
        return {"libraries": _shape(libs)}

    if method == "kb.libs.remove":
        name = params.get("name", "")
        libs = [it for it in libs if it.get("name") != name]
        cfgmod.save({"kb_libraries": libs})
        return {"libraries": _shape(libs)}

    return {}


def _enabled_libs(cfg: dict) -> list[dict]:
    return [it for it in (cfg.get("kb_libraries") or []) if it.get("enabled")]


# 「库里有什么/列出文件」这类元问题的识别模式。
# 匹配不到就正常走语义检索，所以宁可窄不可宽——误伤会多花一次全表扫描。
_META_Q_RE = re.compile(
    r"(哪些|什么|那些|都有啥).{0,8}(文件|文档|资料|内容)|"
    r"文件(列表|目录|清单|名)|文档(列表|清单)|"
    r"知识库(里|中|都)?(有|包含|存|放)|"
    r"(列出|列举|看看|介绍)(一下)?(库|知识库)?.{0,4}(文件|文档|资料)|"
    r"多少(个)?(文件|文档|资料)")


def _kb_doc_list(cfg: dict) -> str | None:
    """收集所有启用库的真实文档清单（名称 + 片段数），给元问题注入用。"""
    libs = _enabled_libs(cfg)
    if not libs:
        return None
    try:
        import lancedb  # type: ignore
    except Exception:
        return None
    kb_dir = ROOT / "kb"
    if kb_dir.is_dir() and str(kb_dir) not in sys.path:
        sys.path.insert(0, str(kb_dir))

    lines: list[str] = []
    total_docs = 0
    for lib in libs:
        path = ROOT / lib.get("path", "")
        if not path.exists():
            continue
        try:
            db = lancedb.connect(str(path))
            table = db.open_table("kb")
            rows = table.to_arrow().to_pylist()
        except Exception:
            continue
        docs: dict[str, int] = {}
        for r in rows:
            sn = r.get("source", "?")
            docs[sn] = docs.get(sn, 0) + 1
        lib_name = lib.get("name", "")
        if lib_name:
            lines.append(f"【分类：{lib_name}】")
        for sn, c in sorted(docs.items()):
            lines.append(f"- {sn}（{c} 片段）")
        total_docs += len(docs)
    if not lines:
        return None
    return f"知识库共 {total_docs} 份文档：\n" + "\n".join(lines)
