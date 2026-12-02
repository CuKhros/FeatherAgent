#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
事件广播

浏览器通过 SSE 订阅，后端把对话过程中的事件推过去。
每个订阅者一个独立队列：慢客户端积压只会阻塞它自己，不会拖累别人。

队列设置了上限。前端如果卡死（比如标签页被挂起），队列会一直涨，
不设上限的话一个僵尸标签页就能把内存吃光。满了就丢最老的，
对话场景丢一条中间状态比 OOM 可接受得多。
"""

from __future__ import annotations

import queue
import threading
import time
from typing import Any

MAX_QUEUE = 256


class EventBus:
    def __init__(self) -> None:
        self._subs: list[queue.Queue] = []
        self._lock = threading.Lock()

    def subscribe(self) -> queue.Queue:
        q: queue.Queue = queue.Queue(maxsize=MAX_QUEUE)
        with self._lock:
            self._subs.append(q)
        return q

    def unsubscribe(self, q: queue.Queue) -> None:
        with self._lock:
            if q in self._subs:
                self._subs.remove(q)

    def publish(self, event: dict[str, Any]) -> None:
        """把事件投递给所有订阅者。非阻塞，队列满了就丢最旧的一条。"""
        event.setdefault("ts", time.time())
        with self._lock:
            subs = list(self._subs)
        for q in subs:
            try:
                q.put_nowait(event)
            except queue.Full:
                try:
                    q.get_nowait()
                    q.put_nowait(event)
                except (queue.Empty, queue.Full):
                    pass

    def subscriber_count(self) -> int:
        with self._lock:
            return len(self._subs)


bus = EventBus()
