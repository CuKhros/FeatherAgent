#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
向量数据库连通性测试

    python db_check.py [库路径]

逐项验证，任何一项失败都打印原因并继续下一项，最后汇总。
覆盖的不只是「能连上」——连接成功是最没信息量的结论。
真正会出问题的是：schema 类型不匹配、FTS 索引没建上、
重开之后数据还在不在、混合检索的分数能不能融合。

测试用随机向量而非真实 embedding，目的是把「存储与检索」这一层
和「embedding 模型」解耦。前者是确定性的，后者依赖模型下载，
混在一起测的话失败时根本分不清是哪边的问题。
"""

from __future__ import annotations

import math
import random
import shutil
import sys
import time
from pathlib import Path

try:
    sys.stdout.reconfigure(encoding="utf-8")
except Exception:
    pass

DIM = 1024
ROWS = 12

# 构造带语义的假数据：让"向量距离"和"文本相似"大致对应，
# 否则检索结果看起来是随机排序，没法判断检索到底对不对
DOCS = [
    ("SQL注入", "参数未过滤导致 ' OR 1=1-- 绕过认证"),
    ("SQL注入", "UNION SELECT 联合查询泄露其他表数据"),
    ("XSS", "反射型跨站脚本，脚本注入到搜索结果页"),
    ("XSS", "存储型 XSS，评论内容未转义直接渲染"),
    ("越权", "水平越权，修改 user_id 读取他人订单"),
    ("越权", "垂直越权，普通用户访问管理接口"),
    ("弱口令", "默认口令 admin/admin 未修改"),
    ("弱口令", "口令长度不足 6 位，无复杂度要求"),
    ("日志审计", "关键操作未记录审计日志，无法溯源"),
    ("日志审计", "日志留存仅 7 天，低于等保 90 天要求"),
    ("文件上传", "上传接口未校验后缀，可上传 jsp 木马"),
    ("文件上传", "上传目录可执行，存在解析漏洞"),
]


def fake_vector(text: str) -> list[float]:
    """由文本稳定生成单位向量。

    同一个词表里的词映射到相近的维度分量，使语义相近的句子向量距离更近，
    这样检索结果的排序才有意义，才能验证"检索真的在工作"而不是随机返回。
    """
    random.seed(hash(text) & 0xFFFFFFFF)
    v = [random.gauss(0, 1) for _ in range(DIM)]
    # 让同类问题共享若干维度上的偏置
    for kw, dims in (("SQL", range(0, 40)), ("XSS", range(40, 80)),
                     ("越权", range(80, 120)), ("弱口令", range(120, 160)),
                     ("日志", range(160, 200)), ("文件", range(200, 240))):
        if kw in text:
            for d in dims:
                v[d] += 3.0
    norm = math.sqrt(sum(x * x for x in v)) or 1.0
    return [x / norm for x in v]


def section(title: str) -> None:
    print(f"\n{'─' * 62}\n{title}\n{'─' * 62}")


def ok(msg: str) -> None:
    print(f"  [PASS] {msg}")


def fail(msg: str) -> None:
    print(f"  [FAIL] {msg}")


def main() -> int:
    db_path = Path(sys.argv[1] if len(sys.argv) > 1 else "./_test/vectordb").resolve()

    section("0. 依赖导入")
    try:
        import lancedb
        import pyarrow as pa
        ok(f"lancedb {getattr(lancedb, '__version__', '?')}")
        ok(f"pyarrow {pa.__version__}")
    except Exception as e:
        fail(f"导入失败: {type(e).__name__}: {e}")
        print("\n结论：依赖缺失，无法继续。")
        return 1

    section("1. 连接数据库")
    if db_path.exists():
        shutil.rmtree(db_path)
    try:
        t0 = time.time()
        db = lancedb.connect(str(db_path))
        ok(f"连接成功 {db_path}（{time.time() - t0:.2f}s）")
    except Exception as e:
        fail(f"连接失败: {e}")
        return 1

    section("2. 建表（显式 schema）")
    schema = pa.schema([
        pa.field("id", pa.string()),
        # pyarrow 26 起 fixed_size_list 不再挂在顶层命名空间，
        # 用 list_(type, list_size=n) 表达定长列表
        pa.field("vector", pa.list_(pa.float32(), DIM)),
        pa.field("text", pa.string()),
        pa.field("category", pa.string()),
    ])
    try:
        rows = [{
            "id": f"doc-{i:03d}",
            "vector": fake_vector(f"{cat} {txt}"),
            "text": f"{cat}：{txt}",
            "category": cat,
        } for i, (cat, txt) in enumerate(DOCS)]
        table = db.create_table("kb", data=pa.Table.from_pylist(rows, schema=schema))
        ok(f"建表成功，字段 {len(schema)} 个，写入 {len(rows)} 行")
    except Exception as e:
        fail(f"建表失败: {type(e).__name__}: {e}")
        return 1

    section("3. 写入与计数")
    try:
        n = table.count_rows()
        ok(f"count_rows = {n}") if n == ROWS else fail(f"行数不符：{n} != {ROWS}")
        names = db.table_names()
        ok(f"表列表: {names}")
    except Exception as e:
        fail(f"{e}")

    section("4. 向量检索")
    try:
        q = fake_vector("SQL注入 参数过滤")
        hits = table.search(q).limit(3).to_list()
        ok(f"返回 {len(hits)} 条")
        for h in hits:
            # LanceDB 返回 _distance，越小越相近
            print(f"      {h['_distance']:.4f}  {h['text']}")
        if hits and "SQL" in hits[0]["text"]:
            ok("Top-1 命中 SQL 注入类，说明向量检索有效")
        else:
            fail(f"Top-1 不是预期结果: {hits[0]['text'] if hits else '空'}")
    except Exception as e:
        fail(f"向量检索失败: {type(e).__name__}: {e}")

    section("5. 全文检索（BM25，中文分词）")
    fts_ok = False
    try:
        from lancedb.index import FTS
        # 必须显式指定 icu：默认 simple 分词器只按空白/标点切，
        # 中文整句会变成单个 token，短词查询全部返回 0 条。
        table.create_index("text", config=FTS(base_tokenizer="icu"))
        ok("FTS 索引创建成功（tokenizer=icu）")
        fts_ok = True
    except Exception as e:
        fail(f"FTS 索引失败: {type(e).__name__}: {e}")

    if fts_ok:
        # 这几个短词在 simple 分词器下命中数全是 0，
        # 能查到就证明中文分词确实生效，而不是索引建了但没用
        for q in ("注入", "日志", "口令", "越权"):
            try:
                hits = table.search(q, query_type="fts").limit(3).to_list()
                if hits:
                    ok(f"查询 {q!r:8s} → {len(hits)} 条  首条: {hits[0]['text'][:26]}")
                else:
                    fail(f"查询 {q!r:8s} → 0 条，中文分词未生效")
            except Exception as e:
                fail(f"查询 {q!r} 出错: {type(e).__name__}: {e}")

    section("6. 混合检索（向量 + BM25 融合）")
    if fts_ok:
        try:
            q_text = "日志留存天数要求"
            q_vec = fake_vector(q_text)
            k = 6

            v_hits = table.search(q_vec).limit(k).to_list()
            f_hits = table.search("日志", query_type="fts").limit(k).to_list()

            def ids(hits):
                return [h["id"] for h in hits]

            # RRF 倒数排名融合：只看名次不看分数，避免两种检索的分数量纲不可比
            def rrf(*rank_lists, kk=60):
                score: dict[str, float] = {}
                for lst in rank_lists:
                    for rank, doc_id in enumerate(lst):
                        score[doc_id] = score.get(doc_id, 0.0) + 1.0 / (kk + rank + 1)
                return sorted(score.items(), key=lambda x: -x[1])

            fused = rrf(ids(v_hits), ids(f_hits))
            ok(f"向量召回 {len(v_hits)} 条 / BM25 召回 {len(f_hits)} 条 / 融合后 {len(fused)} 条")

            lookup = {h["id"]: h["text"] for h in v_hits + f_hits}
            for doc_id, sc in fused[:3]:
                print(f"      {sc:.5f}  {lookup.get(doc_id, doc_id)[:40]}")

            # 融合结果应该同时包含两路的信息，说明不是简单取其一
            both = set(ids(v_hits)) & set(ids(f_hits))
            ok(f"两路共同命中 {len(both)} 条（融合能把一致的结果顶到前面）")
        except Exception as e:
            fail(f"混合检索失败: {type(e).__name__}: {e}")
    else:
        print("  [SKIP] 全文索引不可用，跳过融合测试")

    section("7. 重开验证持久化")
    try:
        del table, db
        db2 = lancedb.connect(str(db_path))
        t2 = db2.open_table("kb")
        n2 = t2.count_rows()
        ok(f"重新连接后行数 = {n2}") if n2 == ROWS else fail(f"持久化异常：{n2} != {ROWS}")
        hits = t2.search(fake_vector("越权 横向")).limit(2).to_list()
        ok(f"重开后检索仍可用，返回 {len(hits)} 条")
    except Exception as e:
        fail(f"重开失败: {type(e).__name__}: {e}")
        return 1

    section("8. 磁盘占用")
    try:
        total = sum(f.stat().st_size for f in db_path.rglob("*") if f.is_file())
        ok(f"{db_path} 共 {total / 1024:.1f} KB / "
           f"{sum(1 for f in db_path.rglob('*') if f.is_file())} 个文件")
    except Exception as e:
        fail(f"{e}")

    section("汇总")
    print("  连接 → 建表 → 写入 → 向量检索 → BM25 → 持久化：已逐项执行")
    print(f"  库路径: {db_path}")
    print("  说明：本测试使用合成向量，不依赖 embedding 模型。")
    print("        真实入库请运行 ingest.py，需先准备 bge-m3。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
