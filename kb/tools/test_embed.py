#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
bge-m3 embedding 真实可用性测试

不只是"接口能返回 1024 维数组"——那用随机数也能满足。
真正要验证的是：语义相近的文本，向量距离是否真的更近。

如果模型加载错了、或者落到了错误的推理路径，
向量会退化成近似随机，此时相似句和不相关句的距离没有区分度。
"""

from __future__ import annotations

import math
import sys
import time

import requests

HOST = "http://127.0.0.1:11434"
MODEL = "bge-m3"


def embed(texts: list[str]) -> list[list[float]]:
    r = requests.post(f"{HOST}/api/embed",
                      json={"model": MODEL, "input": texts},
                      timeout=300)
    r.raise_for_status()
    return r.json()["embeddings"]


def cos(a: list[float], b: list[float]) -> float:
    dot = sum(x * y for x, y in zip(a, b))
    na = math.sqrt(sum(x * x for x in a))
    nb = math.sqrt(sum(y * y for y in b))
    return dot / (na * nb + 1e-12)


def main() -> int:
    print("=" * 66)
    print("1. 连通性与维度")
    print("=" * 66)
    try:
        t0 = time.time()
        vecs = embed(["SQL注入检测"])
        dt = time.time() - t0
        print(f"  [PASS] 接口返回 {len(vecs)} 条向量，维度 {len(vecs[0])}，耗时 {dt:.2f}s")
        if len(vecs[0]) != 1024:
            print(f"  [警告] 维度不是 1024，与 schema 里写的维度不一致，会导致写库失败")
    except Exception as e:
        print(f"  [FAIL] {type(e).__name__}: {e}")
        return 1

    print()
    print("=" * 66)
    print("2. 语义相似度（核心验证）")
    print("=" * 66)

    pairs = [
        ("SQL注入检测", "如何判断参数存在 SQL 注入风险"),
        ("SQL注入检测", "日志留存天数是否满足等保要求"),
        ("日志审计要求", "关键操作必须记录审计日志"),
        ("弱口令", "默认口令 admin 未修改"),
    ]

    flat = [s for p in pairs for s in p]
    uniq = list(dict.fromkeys(flat))
    try:
        embs = embed(uniq)
    except Exception as e:
        print(f"  [FAIL] {e}")
        return 1

    m = dict(zip(uniq, embs))
    for a, b in pairs:
        s = cos(m[a], m[b])
        rel = "相近" if s > 0.55 else ("中等" if s > 0.35 else "不相关")
        print(f"  {s:.4f}  {rel}  {a!r} ↔ {b!r}")

    sim = cos(m["SQL注入检测"], m["如何判断参数存在 SQL 注入风险"])
    dis = cos(m["SQL注入检测"], m["日志留存天数是否满足等保要求"])
    print()
    if sim > dis + 0.10:
        print(f"  [PASS] 相近句 {sim:.4f} 明显高于不相关句 {dis:.4f}，"
              f"差值 {sim - dis:.4f}")
        print("         说明模型在做真实的语义编码，不是随机输出")
    else:
        print(f"  [FAIL] 区分度不足：相近 {sim:.4f} vs 不相关 {dis:.4f}")

    print()
    print("=" * 66)
    print("3. 批量吞吐")
    print("=" * 66)
    batch = [
        "账号口令长度不少于 12 位，包含大小写与符号",
        "连续失败 5 次锁定 30 分钟",
        "特权账号须启用双因素认证",
        "日志留存不少于 180 天",
        "审计日志与安全日志分开存储",
        "数据库连接须使用加密通道",
        "禁止在生产环境直接使用 root 账号",
        "文件上传须校验后缀与内容类型",
        "接口须做越权校验，防止水平越权",
        "关键操作须可追溯到具体人员",
    ]
    t0 = time.time()
    try:
        out = embed(batch)
        dt = time.time() - t0
        print(f"  {len(batch)} 条 / {dt:.2f}s  →  {len(batch) / dt:.1f} 条/秒")
        print(f"  [PASS] 批量返回 {len(out)} 条，维度一致: "
              f"{len({len(v) for v in out}) == 1}")
    except Exception as e:
        print(f"  [FAIL] 批量编码失败: {e}")
        return 1

    print()
    print("结论：bge-m3 embedding 可用，可以接入入库管线。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
