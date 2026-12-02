#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
开发模式文件监听

只在 `python -m webapp --dev` 时启用。

用途：改完 webapp/static/ 下的 HTML / CSS / JS，浏览器自动刷新，
不用手动按 F5。改的是后端 .py 文件时只提示重启——Python 进程内的模块
没法安全热替换，假装能热重载只会让人以为改动生效了其实没有。

实现用轮询而不是 inotify / ReadDirectoryChangesW：
前者跨平台零依赖，后者在 Windows 上要额外处理句柄和缓冲区溢出。
这里监听的文件总共十来个，1 秒扫一次的代价可以忽略。
"""

from __future__ import annotations

import threading
import time
from pathlib import Path

from .events import bus

WATCH_DIRS = ("webapp/static",)
WATCH_SUFFIX = {".html", ".css", ".js", ".png", ".ico", ".svg"}


class DevWatcher(threading.Thread):
    def __init__(self, root: Path, interval: float = 1.0):
        super().__init__(daemon=True, name="dev-watcher")
        self.root = root
        self.interval = interval
        self._stop = threading.Event()
        self._mtimes: dict[str, float] = {}
        self._py_mtimes: dict[str, float] = {}
        self._primed = False

    def stop(self) -> None:
        self._stop.set()

    # ---- 扫描 ----

    def _scan_static(self) -> list[str]:
        changed: list[str] = []
        for rel in WATCH_DIRS:
            d = self.root / rel
            if not d.is_dir():
                continue
            for p in d.rglob("*"):
                if not p.is_file() or p.suffix.lower() not in WATCH_SUFFIX:
                    continue
                key = str(p)
                try:
                    m = p.stat().st_mtime
                except OSError:
                    continue
                old = self._mtimes.get(key)
                if old is not None and abs(m - old) > 1e-6:
                    changed.append(p.name)
                self._mtimes[key] = m
        return changed

    def _scan_py(self) -> list[str]:
        changed: list[str] = []
        d = self.root / "webapp"
        if not d.is_dir():
            return changed
        for p in d.glob("*.py"):
            key = str(p)
            try:
                m = p.stat().st_mtime
            except OSError:
                continue
            old = self._py_mtimes.get(key)
            if old is not None and abs(m - old) > 1e-6:
                changed.append(p.name)
            self._py_mtimes[key] = m
        return changed

    # ---- 主循环 ----

    def run(self) -> None:
        # 先扫一遍建立基线，否则启动瞬间会把所有文件都当成「刚改过」
        self._scan_static()
        self._scan_py()
        self._primed = True

        while not self._stop.wait(self.interval):
            static_changed = self._scan_static()
            if static_changed:
                print(f"[dev] 前端变更: {', '.join(static_changed)} → 自动刷新")
                bus.publish({"kind": "dev.reload",
                             "payload": {"files": static_changed}})

            py_changed = self._scan_py()
            if py_changed:
                print(f"[dev] 后端变更: {', '.join(py_changed)} → 请重启服务生效")
                bus.publish({"kind": "dev.notice",
                             "payload": {"text": "后端代码已修改，需重启服务"}})
