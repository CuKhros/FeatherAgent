#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
配置读写

配置文件放在项目根目录的 config.json，和 Rust 内核共用同一份位置约定，
切换运行方式（网页版 / 原生版）时不需要重新配置。

设计要点
--------
1. 缺字段一律用默认值补齐，而不是整份覆盖。这样老版本的 config.json
   在新增配置项之后仍然能直接用，不会因为少一个键就启动失败。
2. 保存用「先写临时文件再替换」，避免写到一半断电导致配置文件损坏——
   配置文件坏了比丢一次设置严重得多。
3. 不在这里做任何路径展开或环境变量替换。展开留给使用方，
   免得保存时把展开后的绝对路径写回去，换台机器就跑不了。
"""

from __future__ import annotations

import json
import os
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
CONFIG_PATH = ROOT / "config.json"

DEFAULTS: dict[str, Any] = {
    "provider": "ollama",
    "base_url": "http://127.0.0.1:11434",
    "model": "kb-analyst",
    "embed_model": "bge-m3",
    "temperature": 0.7,
    "context_window": 16384,
    "max_turns": 6,
    "workspace_root": "",
    "auto_allow_safe": True,
    "system_prompt": (
        "你是一名网络安全分析助手，服务于授权的安全测试、应急响应与防守研判工作。\n"
        "回答直接给结论，不要复述问题。涉及判定时区分「确定」与「推测」，说明依据。"
    ),
    "kb_enabled": True,
    "kb_db": "kb/data/kbdb",
    # 知识库可以按业务分库：网络安全、网络搭建各建一个，
    # 对话时只检索 enabled 的那些。path 相对项目根目录。
    "kb_libraries": [
        {"name": "默认", "path": "kb/data/kbdb", "enabled": True},
    ],
}


def load() -> dict[str, Any]:
    """读取配置，缺失的键用默认值补齐。文件不存在时返回全默认。"""
    cfg = dict(DEFAULTS)
    if CONFIG_PATH.exists():
        try:
            raw = json.loads(CONFIG_PATH.read_text(encoding="utf-8"))
            if isinstance(raw, dict):
                cfg.update({k: v for k, v in raw.items() if k in DEFAULTS})
        except (json.JSONDecodeError, OSError):
            # 文件损坏时用默认值继续，不要把整个服务卡死
            pass
    return cfg


def save(patch: dict[str, Any]) -> dict[str, Any]:
    """合并写入。只接受 DEFAULTS 里声明过的键，避免前端塞进来奇怪的字段。"""
    cfg = load()
    for k, v in patch.items():
        if k in DEFAULTS:
            cfg[k] = v

    CONFIG_PATH.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=str(CONFIG_PATH.parent), suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(cfg, f, ensure_ascii=False, indent=2)
        os.replace(tmp, CONFIG_PATH)
    except Exception:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise
    return cfg


def public_view(cfg: dict[str, Any]) -> dict[str, Any]:
    """给前端看的配置。目前没有密钥字段，保留这个函数是为了以后加
    API Key 时有一个统一的脱敏出口，不至于到处补 if。"""
    return dict(cfg)
