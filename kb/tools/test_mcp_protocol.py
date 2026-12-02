#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
MCP 协议层测试

用子进程真实的收发报文，验证两件事：
  1. 响应是合法的 JSON-RPC 2.0
  2. stdout 里除了报文没有别的东西（这是最容易翻车的地方：
     Python 里任何一个 print 漏到 stdout，客户端都会解析失败）

两种分帧都测：标准 MCP 的换行分帧，和 FeatherAgent 的 4 字节长度前缀。
"""

from __future__ import annotations

import json
import struct
import subprocess
import sys
from pathlib import Path

PY = sys.executable
BRIDGE = Path(__file__).resolve().parent.parent / "mcp_bridge.py"


def call_line_mode() -> int:
    """标准 MCP：一行一个 JSON。"""
    print("=" * 62)
    print("模式 A：换行分帧（标准 MCP）")
    print("=" * 62)

    proc = subprocess.Popen(
        [PY, str(BRIDGE), "--framing", "line"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        text=True, encoding="utf-8", bufsize=1,
    )

    reqs = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                    "clientInfo": {"name": "test", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
    ]

    bad = 0
    for r in reqs:
        proc.stdin.write(json.dumps(r, ensure_ascii=False) + "\n")
    proc.stdin.flush()

    got = []
    for _ in range(2):               # 通知没有响应，期望 2 条回复
        line = proc.stdout.readline()
        if not line:
            break
        got.append(line.rstrip("\n"))

    proc.stdin.close()
    try:
        proc.wait(timeout=20)
    except subprocess.TimeoutExpired:
        proc.kill()
    err = proc.stderr.read()

    for line in got:
        try:
            obj = json.loads(line)
            if obj.get("jsonrpc") != "2.0":
                print(f"  [FAIL] 不是 JSON-RPC: {line[:80]}")
                bad += 1
            else:
                print(f"  [ok] id={obj.get('id')} result={list((obj.get('result') or {}).keys())}")
        except json.JSONDecodeError:
            print(f"  [FAIL] 非法 JSON（说明有杂讯漏到 stdout）: {line[:100]}")
            bad += 1

    # stderr 里应该能看到分帧方式和就绪日志
    if "就绪" in err:
        print(f"  [ok] stderr 正常承载诊断输出（{len(err.splitlines())} 行）")
    else:
        print(f"  [warn] stderr 未见就绪日志")
    return bad


def call_length_mode() -> int:
    """FeatherAgent：u32 小端长度 + body。"""
    print()
    print("=" * 62)
    print("模式 B：4 字节长度前缀（FeatherAgent 插件契约）")
    print("=" * 62)

    proc = subprocess.Popen(
        [PY, str(BRIDGE), "--framing", "length"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )

    def send(obj):
        body = json.dumps(obj, ensure_ascii=False).encode("utf-8")
        proc.stdin.write(struct.pack("<I", len(body)) + body)
        proc.stdin.flush()

    def recv():
        head = proc.stdout.read(4)
        if len(head) < 4:
            return None
        n = struct.unpack("<I", head)[0]
        return json.loads(proc.stdout.read(n))

    send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
    r1 = recv()
    ok1 = r1 and r1.get("result", {}).get("serverInfo", {}).get("name") == "kb-bridge"
    print(f"  [{'ok' if ok1 else 'FAIL'}] initialize -> "
          f"{(r1 or {}).get('result', {}).get('serverInfo')}")

    send({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
    r2 = recv()
    n_tools = len((r2 or {}).get("result", {}).get("tools", []))
    print(f"  [{'ok' if n_tools == 3 else 'FAIL'}] tools/list -> {n_tools} 个工具")

    send({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
          "params": {"name": "kb_stats", "arguments": {}}})
    r3 = recv()
    txt = ((r3 or {}).get("result", {}).get("content") or [{}])[0].get("text", "")
    ok3 = '"chunks"' in txt
    print(f"  [{'ok' if ok3 else 'FAIL'}] tools/call kb_stats -> {txt[:60]!r}")

    proc.stdin.close()
    try:
        proc.wait(timeout=20)
    except subprocess.TimeoutExpired:
        proc.kill()

    return 0 if (ok1 and n_tools == 3 and ok3) else 1


def main() -> int:
    bad = call_line_mode()
    bad += call_length_mode()

    print()
    print("=" * 62)
    if bad == 0:
        print("结论：协议层通过，两种分帧都能正确收发")
    else:
        print(f"结论：{bad} 项失败")
    print("=" * 62)
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
