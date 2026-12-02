#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
本地模型客户端

网页版不需要 Rust 内核也能对话，靠的就是这一层：直接说 Ollama 的 HTTP 接口。

关于「有时候连不上」
--------------------
Ollama 是独立进程，连接失败有两类完全不同的原因，混在一起看就只剩
「连不上」三个字，没法排查：

  1. 服务没起 / 端口不通   —— 重试一百次也没用，必须让用户去启动
  2. 服务在，但正忙       —— 模型加载中、队列排满，等几秒就好

所以这里把两者分开：连接被拒立刻报错并给出启动指引，其他网络错误退避重试。
另外读取超时给到 600 秒，因为 8B 模型首次加载要几十秒，用默认超时会误判成失败。

设计要点
--------
1. 只用 Ollama 原生 /api/*，不绕 OpenAI 兼容层——原生接口的 keep_alive
   和 stream 行为稳定，兼容层随版本漂移。
2. 流式解析容忍半行。NDJSON 可能被网络切成两半，必须在缓冲区攒够一行再解析。
3. keep_alive 默认 30 分钟。默认 5 分钟的话，用户思考一会儿再问，模型就被卸载，
   下次请求要重新加载，表现成「突然卡住很久」。
"""

from __future__ import annotations

import json
import time
import urllib.error
import urllib.request
from typing import Iterator


class OllamaError(RuntimeError):
    """带可操作提示的错误。message 直接展示给用户，所以要写人话。"""


class Ollama:
    # 连接超时和读取超时分开设：连不上通常几毫秒就返回，
    # 而模型加载 + 生成可能要几分钟。
    CONNECT_TIMEOUT = 8
    READ_TIMEOUT = 600

    def __init__(self, base_url: str = "http://127.0.0.1:11434", timeout: int | None = None):
        # 统一成 127.0.0.1：localhost 在部分 Windows 环境会先解析成 ::1，
        # 而 Ollama 只监听 IPv4，导致连接被拒。
        url = (base_url or "").strip().rstrip("/")
        url = url.replace("//localhost:", "//127.0.0.1:")
        self.base_url = url or "http://127.0.0.1:11434"
        self.timeout = timeout or self.READ_TIMEOUT

    # ---------------------------------------------------------------- 底层

    def _do(self, path: str, payload: dict | None, timeout: int):
        if payload is not None:
            data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            req = urllib.request.Request(
                f"{self.base_url}{path}", data=data,
                headers={"Content-Type": "application/json"}, method="POST")
        else:
            req = urllib.request.Request(f"{self.base_url}{path}", method="GET")

        try:
            return urllib.request.urlopen(req, timeout=timeout)
        except urllib.error.HTTPError as e:
            body = e.read().decode("utf-8", "replace")[:300]
            if e.code == 404:
                raise OllamaError(
                    "模型不存在（HTTP 404）。先用 ollama pull 拉取模型。\n"
                    f"详情: {body}") from e
            raise OllamaError(f"Ollama 返回 {e.code}: {body}") from e
        except urllib.error.URLError as e:
            reason = e.reason
            if isinstance(reason, ConnectionRefusedError) or "refused" in str(reason).lower():
                raise OllamaError(
                    f"Ollama 没有在 {self.base_url} 运行。\n"
                    "请启动 Ollama（开始菜单或桌面图标），"
                    "等托盘出现图标后重试。") from e
            if isinstance(reason, TimeoutError) or "timed out" in str(reason).lower():
                raise OllamaError(
                    f"连接 {self.base_url} 超时。\n"
                    "可能是防火墙拦截，或 Ollama 正在启动，稍等几秒再试。") from e
            raise OllamaError(f"网络错误：{reason}") from e
        except (TimeoutError, OSError) as e:
            raise OllamaError(f"连接失败：{e}") from e

    def _get(self, path: str, timeout: int = 10) -> dict:
        resp = self._do(path, None, timeout)
        with resp:
            return json.loads(resp.read().decode("utf-8"))

    # ---------------------------------------------------------------- 能力查询

    def alive(self) -> bool:
        try:
            self._get("/api/tags", timeout=self.CONNECT_TIMEOUT)
            return True
        except OllamaError:
            return False

    def models(self) -> list[str]:
        try:
            data = self._get("/api/tags")
        except OllamaError:
            return []
        return [m.get("name", "") for m in data.get("models", []) if m.get("name")]

    def loaded(self) -> list[str]:
        """当前已加载进显存的模型。用来判断「这一问会不会卡几十秒」。"""
        try:
            data = self._get("/api/ps", timeout=self.CONNECT_TIMEOUT)
        except OllamaError:
            return []
        return [m.get("name", "") for m in data.get("models", []) if m.get("name")]

    def _show(self, model: str) -> dict:
        """POST /api/show 的原始返回。失败返回空 dict 而不是抛异常——
        能力检测是「锦上添花」的调用，不能因为查不到就影响主流程。"""
        try:
            data = json.dumps({"model": model}, ensure_ascii=False).encode("utf-8")
            req = urllib.request.Request(
                f"{self.base_url}/api/show", data=data,
                headers={"Content-Type": "application/json"}, method="POST")
            with urllib.request.urlopen(req, timeout=self.CONNECT_TIMEOUT) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except (urllib.error.URLError, OSError, ValueError,
                json.JSONDecodeError):
            return {}

    def thinking_support(self, model: str) -> bool:
        """判断模型是否支持深度思考。

        两级判断：
        1. 官方 capabilities 字段（较新 Ollama 版本）里带 "thinking"；
        2. 查不到 capabilities 时退回模板启发式：Qwen3 / DeepSeek-R1
           这类思考模型的聊天模板里都有 <think> 结构。
           误报的代价只是多显示一个开关（后端对不支持会自动降级），
           漏报的代价是用户用不了已有的能力——所以宁可往「支持」判。
        """
        data = self._show(model)
        if not data:
            return False
        caps = data.get("capabilities")
        if isinstance(caps, list):
            return "thinking" in [str(c) for c in caps]
        return "<think>" in (data.get("template") or "")

    def probe(self, model: str = "") -> dict:
        """一次性诊断，给设置页的「连接检测」用。返回结构化结果而不是抛异常。"""
        out = {
            "online": False,
            "base_url": self.base_url,
            "models": [],
            "loaded": [],
            "model_present": False,
            "model_loaded": False,
            "thinking": False,
            "error": "",
        }
        try:
            data = self._get("/api/tags", timeout=self.CONNECT_TIMEOUT)
            out["online"] = True
            out["models"] = [m.get("name", "") for m in data.get("models", []) if m.get("name")]
            out["loaded"] = self.loaded()
            if model:
                base = model.split(":")[0]
                out["model_present"] = any(m.split(":")[0] == base for m in out["models"])
                out["model_loaded"] = any(m.split(":")[0] == base for m in out["loaded"])
                out["thinking"] = self.thinking_support(model)
        except OllamaError as e:
            out["error"] = str(e)
        return out

    # ---------------------------------------------------------------- 对话

    def chat_stream(self, model: str, messages: list[dict],
                    temperature: float = 0.7,
                    keep_alive: str = "30m",
                    think: bool = False) -> Iterator[dict]:
        """流式对话，逐块 yield。

        连接阶段失败会重试一次（Ollama 可能刚重启）；
        一旦开始收数据就不再重试——重试会让回答重复。

        think=True 时如果模型不支持思考，Ollama 会直接报 400。
        这里做一次自动降级：把 think 关掉重试，而不是把错误甩给用户——
        开关只在支持思考的模型上出现，但用户可能中途换了模型。
        """
        def _payload(with_think: bool) -> dict:
            return {
                "model": model,
                "messages": messages,
                "stream": True,
                "think": with_think,
                "keep_alive": keep_alive,
                "options": {"temperature": temperature},
            }

        resp = None
        last_err: Exception | None = None
        for attempt in range(2):
            try:
                resp = self._do("/api/chat", _payload(think), self.timeout)
                break
            except OllamaError as e:
                last_err = e
                if "没有在" in str(e):   # 服务没起，重试无意义
                    raise
                # 不支持思考：降级为普通对话重试一次（只降一次，不循环）
                if think and "400" in str(e):
                    think = False
                    continue
                if attempt == 0:
                    time.sleep(1.5)

        if resp is None:
            raise last_err or OllamaError("无法连接 Ollama")

        buf = b""
        with resp:
            while True:
                chunk = resp.read(4096)
                if not chunk:
                    break
                buf += chunk
                while b"\n" in buf:
                    line, buf = buf.split(b"\n", 1)
                    line = line.strip()
                    if not line:
                        continue
                    try:
                        obj = json.loads(line.decode("utf-8"))
                    except json.JSONDecodeError:
                        continue
                    msg = obj.get("message") or {}
                    piece = msg.get("content") or ""
                    think_piece = msg.get("thinking") or ""
                    done = bool(obj.get("done"))
                    yield {
                        "delta": piece,
                        "thinking": think_piece,
                        "done": done,
                        "eval_count": obj.get("eval_count", 0),
                        "eval_duration": obj.get("eval_duration", 0),
                        "prompt_eval_count": obj.get("prompt_eval_count", 0),
                    }
                    if done:
                        return

    def chat(self, model: str, messages: list[dict],
             temperature: float = 0.7) -> str:
        parts: list[str] = []
        for piece in self.chat_stream(model, messages, temperature):
            parts.append(piece["delta"])
            if piece["done"]:
                break
        return "".join(parts).strip()
