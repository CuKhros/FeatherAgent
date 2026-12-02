#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
知识库问答（完整 RAG 闭环）

    python query.py "如何加固账号口令？" [--k 5] [--no-llm]

链路：问题 → bge-m3 编码 → 向量检索 + BM25 检索 → RRF 融合 → 拼上下文
      → kb-analyst 生成回答（带来源标注）

设计要点
--------
1. 混合检索而不是纯向量。安全知识库里 CVE 编号、端口号、函数名这类
   精确 token，embedding 往往抓不住，必须靠 BM25 兜底，再用 RRF 融合。
   两路分数不可直接相加（一个越大越好、一个越小越好），所以只看名次。

2. 上下文里显式标注 [1][2] 来源，并要求模型引用。
   没有来源标注时，模型很容易把检索到的片段和自己的先验知识混在一起，
   事后无法判断哪句是文档里的、哪句是它编的。

3. embedding 模型和生成模型是两个。Ollama 会在两者间切换并卸载，
   一来一回要几十秒。所以这里给两次调用分别设 keep_alive，
   让它们在显存允许的情况下同时驻留。8 GB 卡上 6.0 + 0.7 GB 刚好放得下。
"""

from __future__ import annotations

import argparse
import os
import re
import sys
import time

import requests

HOST = "http://127.0.0.1:11434"
EMBED_MODEL = os.environ.get("FEATHER_EMBED_MODEL", "bge-m3")
CHAT_MODEL = "kb-analyst"
DB_PATH = "./data/kbdb"
TABLE = "kb"


def embed_one(text: str) -> list[float]:
    r = requests.post(f"{HOST}/api/embed",
                      json={"model": EMBED_MODEL, "input": [text],
                            "keep_alive": "30m"},
                      timeout=300)
    r.raise_for_status()
    return r.json()["embeddings"][0]


def rrf(rank_lists: list[list[str]], k: int = 60) -> list[tuple[str, float]]:
    """倒数排名融合。只用名次不用分数，规避两路分数量纲不可比的问题。"""
    score: dict[str, float] = {}
    for lst in rank_lists:
        for rank, doc_id in enumerate(lst):
            score[doc_id] = score.get(doc_id, 0.0) + 1.0 / (k + rank + 1)
    return sorted(score.items(), key=lambda x: -x[1])


def search(db, question: str, k: int = 5) -> list[dict]:
    t0 = time.time()
    vec = embed_one(question)
    t_embed = time.time() - t0

    table = db.open_table(TABLE)

    # 向量路
    try:
        v_hits = table.search(vec).limit(k * 2).to_list()
    except Exception as e:
        print(f"  [警告] 向量检索失败: {e}")
        v_hits = []

    # BM25 路
    try:
        f_hits = table.search(question, query_type="fts").limit(k * 2).to_list()
    except Exception as e:
        print(f"  [警告] 全文检索失败: {e}")
        f_hits = []

    pool = {h["id"]: h for h in v_hits + f_hits}
    fused = rrf([[h["id"] for h in v_hits], [h["id"] for h in f_hits]])

    # 按正文去重。同一份文档存在 .doc 和 .docx 两个副本、或者同一段落
    # 在多处重复出现时，融合结果里会出现内容完全相同的多个块，
    # 白白占掉上下文预算，还会让模型重复引用同一个来源。
    seen: set[str] = set()
    deduped: list[tuple[str, float]] = []
    dropped = 0
    for doc_id, score in fused:
        h = pool.get(doc_id)
        if not h:
            continue
        key = " ".join(h["text"].split())[:200]
        if key in seen:
            dropped += 1
            continue
        seen.add(key)
        deduped.append((doc_id, score))

    out = []
    for doc_id, score in deduped[:k]:
        h = dict(pool[doc_id])
        h["_rrf"] = score
        out.append(h)

    print(f"  检索耗时 {time.time() - t0:.2f}s"
          f"（embedding {t_embed:.2f}s）  向量 {len(v_hits)} / BM25 {len(f_hits)}"
          f" → 融合 {len(fused)} → 去重后取 {len(out)}"
          + (f"（丢弃重复 {dropped}）" if dropped else ""))
    return out


def build_prompt(question: str, chunks: list[dict]) -> str:
    blocks = []
    for i, c in enumerate(chunks, 1):
        src = c.get("source", "?")
        crumb = c.get("breadcrumb", "")
        blocks.append(f"[{i}] 来源：{crumb or src}\n{c['text']}")
    ctx = "\n\n".join(blocks)

    return (
        f"以下是知识库中检索到的资料片段：\n\n{ctx}\n\n"
        f"请仅依据以上资料回答问题，并在引用处标注 [编号]。\n"
        f"如果资料中没有答案，直接说“资料中未提及”，不要推测。\n\n"
        f"问题：{question}"
    )


def generate(prompt: str) -> tuple[str, dict]:
    t0 = time.time()
    # think=False 是 Ollama 的 API 级开关，比在 system 里写 /no_think 更彻底：
    # 后者只是提示词软约束，模型偶尔仍会吐出一个空的思考块，
    # 前端就会看到残留的 think 字样。
    r = requests.post(f"{HOST}/api/generate",
                      json={"model": CHAT_MODEL, "prompt": prompt,
                            "stream": False, "think": False,
                            "keep_alive": "30m"},
                      timeout=600)
    r.raise_for_status()
    d = r.json()
    dt = time.time() - t0

    text = (d.get("response") or "").strip()
    # 双保险：万一服务端忽略了 think 参数，这里把残留标记剥掉
    text = re.sub(r"^\s*(?:think|思考)\s*", "", text)
    text = re.sub(r"</?think>", "", text).strip()

    stats = {
        "wall": dt,
        "tokens": d.get("eval_count", 0),
        "tps": d.get("eval_count", 0) / max(d.get("eval_duration", 1) / 1e9, 0.001),
    }
    return text, stats


# ---------------------------------------------------------------- 库概览

# 「库里有什么」这类是元问题，问的是库本身而不是库里的知识。
# 走 RAG 必然检索不到答案，模型只能回"资料中未提及"——技术上正确，
# 但用户真正想要的是目录。所以这类问题直接查统计，不调模型。
META_PATTERNS = (
    "库里有什么", "库里是", "库里有",
    "数据库里", "数据库中有什么", "数据库内容",
    "有哪些文档", "有哪些文件", "包含什么", "包含哪些",
    "多少个片段", "多少块", "知识库内容", "知识库里有",
    "统计", "概览", "目录结构", "装了些什么",
)


def is_meta_question(q: str) -> bool:
    q = q.strip()
    return any(p in q for p in META_PATTERNS)


def show_stats(db) -> int:
    """直接读库，输出目录结构与分布。不调用任何模型。"""
    table = db.open_table(TABLE)
    try:
        rows = table.to_arrow().to_pylist()
    except Exception:
        rows = table.search().limit(100000).to_list()

    if not rows:
        print("库是空的。先运行 ingest.py 入库。")
        return 0

    by_source: dict[str, list[dict]] = {}
    kind_count: dict[str, int] = {}
    total_tokens = 0

    for r in rows:
        by_source.setdefault(r.get("source", "?"), []).append(r)
        k = r.get("kind", "text")
        kind_count[k] = kind_count.get(k, 0) + 1
        total_tokens += r.get("tokens", 0) or 0

    print(f"库路径   : {db.uri if hasattr(db, 'uri') else DB_PATH}")
    print(f"总片段   : {len(rows)} 块，约 {total_tokens:,} tokens")
    print(f"文档数   : {len(by_source)}")
    print(f"块类型   : " + "，".join(f"{k} {v}" for k, v in sorted(kind_count.items())))
    print()
    print("文档明细：")
    for src, items in sorted(by_source.items()):
        kinds: dict[str, int] = {}
        for it in items:
            kk = it.get("kind", "text")
            kinds[kk] = kinds.get(kk, 0) + 1
        detail = "，".join(f"{k}×{v}" for k, v in sorted(kinds.items()))
        print(f"  · {src}")
        print(f"      {len(items)} 块（{detail}）")

        # 每篇文档的小节名，让人一眼看出内容范围
        crumbs = []
        for it in items:
            br = it.get("breadcrumb", "")
            if br and br not in crumbs:
                crumbs.append(br)
        for br in crumbs[:6]:
            print(f"        - {br}")
        if len(crumbs) > 6:
            print(f"        … 另有 {len(crumbs) - 6} 个来源分组")

    print()
    print("提示：想看某篇文档的完整解析结果，用 preview.py 打开浏览界面。")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("question", nargs="?", default="账号口令有哪些强制要求？")
    ap.add_argument("--k", type=int, default=5)
    ap.add_argument("--no-llm", action="store_true", help="只检索不生成，便于验证召回")
    ap.add_argument("--stats", action="store_true", help="只看库概览，不做检索")
    ap.add_argument("--db", default=DB_PATH)
    args = ap.parse_args()

    import lancedb
    db = lancedb.connect(args.db)

    # 库概览不走向量检索：问"库里有什么"时检索必然失败，
    # 因为答案不在任何片段里，而在库的结构本身。
    if args.stats or is_meta_question(args.question):
        print("=" * 68)
        print("知识库概览")
        print("=" * 68)
        return show_stats(db)

    print("=" * 68)
    print(f"问题：{args.question}")
    print("=" * 68)

    chunks = search(db, args.question, args.k)
    if not chunks:
        print("  未检索到任何片段。")
        return 1

    print("\n检索结果：")
    for i, c in enumerate(chunks, 1):
        text = c["text"].replace("\n", " ")
        print(f"  [{i}] rrf={c['_rrf']:.5f}  {c.get('kind','?'):6s}  {text[:60]}")

    if args.no_llm:
        return 0

    print("\n" + "=" * 68)
    print("生成回答")
    print("=" * 68)

    prompt = build_prompt(args.question, chunks)
    try:
        ans, st = generate(prompt)
    except Exception as e:
        print(f"  [FAIL] 生成失败: {type(e).__name__}: {e}")
        return 1

    print(ans)
    print()
    print(f"--- {st['tokens']} tokens / {st['wall']:.1f}s / {st['tps']:.1f} tok/s ---")
    return 0


if __name__ == "__main__":
    sys.exit(main())
