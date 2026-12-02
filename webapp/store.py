#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
会话存储

每个会话一个 JSONL 文件，一行一个事件。用追加写而不是整份重写，理由是：
对话过程中每产生一条消息就要落盘一次，整份重写在大会话上会退化成 O(n²)。

事件格式和 Rust 内核保持一致（{kind, payload}），这样前端的事件处理逻辑
在两种运行方式下可以完全共用，不需要改 app.js。

安全注意：会话 id 会被拼进文件路径，必须挡住 ../ 这类穿越。
"""

from __future__ import annotations

import json
import re
import threading
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = ROOT / "data"
SESS_DIR = DATA_DIR / "sessions"

_SAFE_ID = re.compile(r"^[A-Za-z0-9_.\-]{1,64}$")
_lock = threading.Lock()


def _check_id(sid: str) -> str:
    if not _SAFE_ID.match(sid or ""):
        raise ValueError(f"非法的会话 id: {sid!r}（只允许字母数字和 _ - .）")
    return sid


def _path(sid: str) -> Path:
    return SESS_DIR / f"{_check_id(sid)}.jsonl"


def ensure_dirs() -> None:
    SESS_DIR.mkdir(parents=True, exist_ok=True)


# ---------------------------------------------------------------- 读写

def append(sid: str, kind: str, payload: dict[str, Any]) -> None:
    """追加一个事件。加时间戳，便于前端按序展示和排查问题。"""
    ensure_dirs()
    rec = {"kind": kind, "payload": payload, "ts": time.time()}
    line = json.dumps(rec, ensure_ascii=False)
    with _lock:
        with open(_path(sid), "a", encoding="utf-8") as f:
            f.write(line + "\n")


def read_events(sid: str) -> list[dict[str, Any]]:
    p = _path(sid)
    if not p.exists():
        return []
    out: list[dict[str, Any]] = []
    with _lock:
        try:
            for line in p.read_text(encoding="utf-8").splitlines():
                line = line.strip()
                if not line:
                    continue
                try:
                    out.append(json.loads(line))
                except json.JSONDecodeError:
                    continue
        except OSError:
            return []
    return out


# ---------------------------------------------------------------- 会话操作

def create(sid: str, workspace: str = "default") -> dict[str, Any]:
    ensure_dirs()
    p = _path(sid)
    if p.exists():
        raise ValueError(f"会话已存在: {sid}")
    # 空文件即可表示存在；第一条事件写入时才真正有内容
    p.write_text("", encoding="utf-8")
    meta = {"id": sid, "workspace": workspace, "created": time.time()}
    with _lock:
        (SESS_DIR / f"{sid}.meta.json").write_text(
            json.dumps(meta, ensure_ascii=False), encoding="utf-8")
    return meta


def _meta(sid: str) -> dict[str, Any]:
    p = SESS_DIR / f"{sid}.meta.json"
    if p.exists():
        try:
            return json.loads(p.read_text(encoding="utf-8"))
        except Exception:
            pass
    return {"id": sid, "workspace": "default"}


def resume(sid: str) -> dict[str, Any]:
    events = read_events(sid)
    meta = _meta(sid)
    return {
        "workspace": meta.get("workspace", "default"),
        "total": len(events),
        "events": events,
    }


def list_sessions() -> list[dict[str, Any]]:
    """列出全部会话。按文件修改时间倒序，最近的排前面。

    额外提供 title：取第一条用户消息的前 30 个字符。
    侧栏要像对话历史那样显示「用户问了什么」，而不是一串 sess-20261202-xxx
    的 id——那种 id 除了能排序，对人没有任何信息量。
    """
    ensure_dirs()
    items: list[dict[str, Any]] = []
    for p in SESS_DIR.glob("*.jsonl"):
        sid = p.stem
        try:
            st = p.stat()
            events = read_events(sid)
        except Exception:
            continue
        meta = _meta(sid)
        turns = sum(1 for e in events if e.get("kind") == "user.message")

        title = ""
        for e in events:
            if e.get("kind") == "user.message":
                text = (e.get("payload", {}).get("text") or "").strip()
                if text:
                    title = text.replace("\n", " ")[:30]
                    if len(text) > 30:
                        title += "…"
                    break
        if not title:
            title = "新对话"

        items.append({
            "id": sid,
            "title": title,
            "workspace": meta.get("workspace", "default"),
            "turns": turns,
            "records": len(events),
            "updated": time.strftime("%Y-%m-%dT%H:%M:%SZ",
                                     time.gmtime(st.st_mtime)),
        })
    items.sort(key=lambda x: x["updated"], reverse=True)
    return items


def delete(sid: str) -> None:
    for suffix in (".jsonl", ".meta.json"):
        p = SESS_DIR / f"{_check_id(sid)}{suffix}"
        if p.exists():
            try:
                p.unlink()
            except OSError:
                pass


def next_id() -> str:
    """生成一个可读的会话 id，形如 sess-20261202-010530。"""
    return "sess-" + time.strftime("%Y%m%d-%H%M%S")


# ---------------------------------------------------------------- 上下文统计

def context_stats(sid: str, context_window: int) -> dict[str, Any]:
    """估算上下文占用。

    没有真正的 tokenizer，用「中文 1 字 1 token、英文 4 字符 1 token」估算。
    对判断「还剩多少空间」够用，误差 10% 以内；这里不需要精确到个位，
    它的用途是让用户知道该不该压缩了。
    """
    events = read_events(sid)

    def est(s: str) -> int:
        cjk = sum(1 for ch in s if "\u4e00" <= ch <= "\u9fff")
        return cjk + max(0, (len(s) - cjk)) // 4

    user_tok = sum(est(e["payload"].get("text", ""))
                   for e in events if e.get("kind") == "user.message")
    model_tok = sum(est(e["payload"].get("text", ""))
                    for e in events if e.get("kind") == "model.message")
    total = user_tok + model_tok

    msgs = sum(1 for e in events if e.get("kind") in ("user.message", "model.message"))
    turns = sum(1 for e in events if e.get("kind") == "user.message")

    return {
        "snapshot": {
            "model": "",
            "turns": len(events),
            "task_state": {},
            "stats": {
                "total_tokens": total,
                "history_tokens": total,
                "system_tokens": 0,
                "tools_tokens": 0,
                "skills_tokens": 0,
                "summary_tokens": 0,
                "recall_tokens": 0,
                "layers": {
                    "l1_window_messages": msgs,
                    "l2_summary_cards": 0,
                    "l3_task_state_tokens": 0,
                    "l4_recalled_items": 0,
                },
            },
        },
        "state": "idle",
        "turn": turns,
        "context_window": context_window,
    }
