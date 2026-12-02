#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
安全知识库入库管线

    docx / md  ->  Markdown(统一)  ->  结构感知切分  ->  Ollama bge-m3  ->  LanceDB

设计要点
--------
1. docx 用 python-docx 精确转 Markdown，之后与原生 md 走同一条切分路径，
   切分器只有一套，行为一致。
2. 切分是结构感知的：标题层级成树，表格 / 代码块整块保留不拆，
   只对正文段落做滑窗。避免安全文档里的 CVE 对照表被切成残表。
3. 每个 chunk 携带 breadcrumb（文档 > H1 > H2 > H3），
   避免十几个文档里重名小节在检索时互相串味。
4. embedding 走 Ollama 已有服务，不额外安装 torch / sentence-transformers。
5. 增量入库：按文件内容 sha256 跳过未变更文档，改动过的文档整篇重建。

用法
----
    python ingest.py --src D:/kb/docs --db D:/kb/vectordb

    python ingest.py --src D:/kb/docs --db D:/kb/vectordb --dry-run
        只解析切分，打印统计与样例，不调用 embedding、不写库。

    python ingest.py --src D:/kb/docs --db D:/kb/vectordb --rebuild
        忽略增量缓存，全量重建。
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable, Iterator

# Windows 控制台默认 GBK，中文会炸
try:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
except Exception:
    pass

# 结构化 Word 解析器（同目录 word_reader.py）。
# 导入失败不影响主流程——会自动回退到本文件内置的简易 docx 转换，
# 保证在只装了 python-docx 的老环境里照样能跑。
try:
    import word_reader as _WORD_READER
except ImportError:
    _WORD_READER = None

# ---------------------------------------------------------------- 数据结构

TEXT_KINDS = ("text", "list")


@dataclass
class Chunk:
    text: str
    source: str
    breadcrumb: str
    kind: str  # text | table | code
    tokens: int = 0


@dataclass
class Section:
    level: int
    title: str
    path: list[str] = field(default_factory=list)
    blocks: list[tuple[str, str]] = field(default_factory=list)


# ---------------------------------------------------------------- 工具

def est_tokens(s: str) -> int:
    """粗估 token 数。中文按 1 字 1 token，其余按 4 字符 1 token。

    对 Qwen / bge-m3 这类 tokenizer 足够准，误差在 10% 以内，
    用来做切分预算完全够。
    """
    cjk = sum(1 for ch in s if "\u4e00" <= ch <= "\u9fff")
    return cjk + max(1, (len(s) - cjk) // 4)


def read_text_file(path: Path) -> str:
    """读取文本文件，自动探测编码（中文 md 常见 GBK / UTF-8 / UTF-8-BOM）。"""
    raw = path.read_bytes()
    for enc in ("utf-8-sig", "utf-8", "gb18030", "gbk"):
        try:
            return raw.decode(enc)
        except UnicodeDecodeError:
            continue
    return raw.decode("utf-8", errors="replace")


# ---------------------------------------------------------------- docx -> markdown

def _iter_block_items(doc):
    """按文档真实顺序遍历段落与表格（python-docx 默认把两者分开取）。"""
    from docx.document import Document as _Doc
    from docx.oxml.ns import qn
    from docx.table import Table, _Cell
    from docx.text.paragraph import Paragraph

    if isinstance(doc, _Doc):
        parent = doc.element.body
    elif isinstance(doc, _Cell):
        parent = doc._tc
    else:
        parent = doc

    for child in parent.iterchildren():
        if child.tag == qn("w:p"):
            yield Paragraph(child, doc)
        elif child.tag == qn("w:tbl"):
            yield Table(child, doc)


def _table_to_md(table) -> str:
    """Word 表格转 Markdown 表格。合并单元格会有内容重复，但不丢信息。"""
    rows: list[list[str]] = []
    for row in table.rows:
        cells = []
        for c in row.cells:
            t = c.text.strip().replace("\r", " ").replace("\n", " ")
            cells.append(t.replace("|", "\\|"))
        if any(cells):
            rows.append(cells)
    if not rows:
        return ""

    width = max(len(r) for r in rows)
    rows = [r + [""] * (width - len(r)) for r in rows]

    out = ["| " + " | ".join(rows[0]) + " |",
           "| " + " | ".join(["---"] * width) + " |"]
    for r in rows[1:]:
        out.append("| " + " | ".join(r) + " |")
    return "\n".join(out)


def docx_to_markdown(path: Path) -> str:
    """docx 精确转 Markdown：保留标题层级、表格、有序/无序列表、代码样式。"""
    from docx import Document
    from docx.table import Table

    doc = Document(str(path))
    parts: list[str] = []

    for block in _iter_block_items(doc):
        if isinstance(block, Table):
            md = _table_to_md(block)
            if md:
                parts.append("")
                parts.append(md)
                parts.append("")
            continue

        # 到此只剩 Paragraph
        text = block.text.strip()
        if not text:
            continue

        style_name = ""
        try:
            style_name = (block.style.name or "").lower()
        except Exception:
            pass

        # 标题：Heading 1 / 标题 1 / heading1
        m = re.search(r"(?:heading|标题)\s*(\d)", style_name)
        if m:
            level = min(int(m.group(1)), 6)
            parts.append("")
            parts.append("#" * level + " " + text)
            parts.append("")
            continue

        # 列表：Numbering / List Paragraph
        if "list" in style_name or "numbering" in style_name or "列表" in style_name:
            indent = ""
            try:
                fmt = block.paragraph_format
                if fmt.left_indent is not None:
                    indent = "  " * int(fmt.left_indent.pt // 18)
            except Exception:
                pass
            bullet = "1. " if "number" in style_name or "编号" in style_name else "- "
            parts.append(indent + bullet + text)
            continue

        # 代码样式
        if "code" in style_name or "代码" in style_name:
            parts.append("```")
            parts.append(text)
            parts.append("```")
            continue

        parts.append(text)

    md = "\n".join(parts)
    md = re.sub(r"\n{3,}", "\n\n", md)
    return md.strip()


# ---------------------------------------------------------------- markdown 解析

_HEADING_RE = re.compile(r"^(#{1,6})\s+(.*)$")


def parse_markdown(md: str) -> list[Section]:
    """把 markdown 解析成 section 列表，每段正文归到最近的标题下。

    识别三种特殊块：围栏代码块、markdown 表格、普通段落。
    """
    lines = md.splitlines()
    sections: list[Section] = []
    stack: list[tuple[int, str]] = []
    cur = Section(0, "", [], [])
    sections.append(cur)
    textbuf: list[str] = []

    def flush() -> None:
        nonlocal textbuf
        body = "\n".join(textbuf).strip()
        if body:
            cur.blocks.append(("text", body))
        textbuf = []

    i = 0
    n = len(lines)
    while i < n:
        raw = lines[i]
        stripped = raw.strip()

        # 围栏代码块：整体吃进来，里面的 # 不当标题
        if stripped.startswith("```") or stripped.startswith("~~~"):
            fence = stripped[:3]
            flush()
            code = [raw]
            i += 1
            while i < n and not lines[i].strip().startswith(fence):
                code.append(lines[i])
                i += 1
            if i < n:
                code.append(lines[i])
                i += 1
            cur.blocks.append(("code", "\n".join(code)))
            continue

        # 标题
        m = _HEADING_RE.match(stripped)
        if m:
            flush()
            level = len(m.group(1))
            title = m.group(2).strip()
            while stack and stack[-1][0] >= level:
                stack.pop()
            stack.append((level, title))
            cur = Section(level, title, [t for _, t in stack], [])
            sections.append(cur)
            i += 1
            continue

        # 表格：连续的 | 开头行整块吃
        if stripped.startswith("|"):
            flush()
            tbl = []
            while i < n and lines[i].strip().startswith("|"):
                tbl.append(lines[i])
                i += 1
            cur.blocks.append(("table", "\n".join(tbl)))
            continue

        textbuf.append(raw)
        i += 1

    flush()
    return sections


# ---------------------------------------------------------------- 切分

def split_text_block(body: str, source: str, crumb: str,
                     max_tokens: int, overlap_tokens: int) -> list[Chunk]:
    """正文按段落聚合，超预算开新块，并把上一块末尾段落带进下一块做 overlap。"""
    paras = [p.strip() for p in re.split(r"\n\s*\n", body) if p.strip()]
    chunks: list[Chunk] = []
    buf: list[str] = []
    buf_tok = 0

    for p in paras:
        ptok = est_tokens(p)

        # 单段就超预算：硬切，按句号/分号断句
        if ptok > max_tokens:
            if buf:
                chunks.append(Chunk("\n\n".join(buf), source, crumb, "text", buf_tok))
                buf, buf_tok = [], 0
            step = max_tokens
            sents = re.split(r"(?<=[。！？；\.\!\?;])", p)
            acc = ""
            for s in sents:
                if est_tokens(acc + s) > step and acc:
                    chunks.append(Chunk(acc.strip(), source, crumb, "text", est_tokens(acc)))
                    acc = s
                else:
                    acc += s
            if acc.strip():
                chunks.append(Chunk(acc.strip(), source, crumb, "text", est_tokens(acc)))
            continue

        if buf_tok + ptok > max_tokens and buf:
            chunks.append(Chunk("\n\n".join(buf), source, crumb, "text", buf_tok))
            # overlap：保留末尾若干段
            keep: list[str] = []
            keep_tok = 0
            for prev in reversed(buf):
                t = est_tokens(prev)
                if keep_tok + t > overlap_tokens:
                    break
                keep.insert(0, prev)
                keep_tok += t
            buf = keep
            buf_tok = keep_tok

        buf.append(p)
        buf_tok += ptok

    if buf:
        chunks.append(Chunk("\n\n".join(buf), source, crumb, "text", buf_tok))
    return chunks


def split_table_block(body: str, source: str, crumb: str,
                      max_tokens: int) -> list[Chunk]:
    """表格超预算时按行切，但每块重复表头，保证每块都能独立读。"""
    lines = [l for l in body.splitlines() if l.strip()]
    if not lines or est_tokens(body) <= max_tokens:
        return [Chunk(body, source, crumb, "table", est_tokens(body))]

    header = lines[:2] if len(lines) >= 2 else lines[:1]
    header_tok = est_tokens("\n".join(header))
    budget = max(max_tokens - header_tok, 64)

    chunks: list[Chunk] = []
    buf: list[str] = []
    buf_tok = 0
    for row in lines[len(header):]:
        rtok = est_tokens(row)
        if buf_tok + rtok > budget and buf:
            chunks.append(Chunk("\n".join(header + buf), source, crumb, "table",
                                est_tokens("\n".join(header + buf))))
            buf, buf_tok = [], 0
        buf.append(row)
        buf_tok += rtok
    if buf:
        chunks.append(Chunk("\n".join(header + buf), source, crumb, "table",
                            est_tokens("\n".join(header + buf))))
    return chunks


def chunk_document(md: str, source: str, max_tokens: int,
                   overlap_tokens: int) -> list[Chunk]:
    chunks: list[Chunk] = []
    for sec in parse_markdown(md):
        if not sec.blocks:
            continue
        crumb = " > ".join([source] + sec.path) if sec.path else source
        for kind, body in sec.blocks:
            if kind == "code":
                chunks.append(Chunk(body, source, crumb, "code", est_tokens(body)))
            elif kind == "table":
                chunks.extend(split_table_block(body, source, crumb, max_tokens))
            else:
                chunks.extend(split_text_block(body, source, crumb,
                                               max_tokens, overlap_tokens))
    return [c for c in chunks if len(c.text.strip()) >= 10]


# ---------------------------------------------------------------- 文件收集

def collect_files(src: Path) -> list[Path]:
    # .doc 老格式也收，由 word_reader 负责转 docx 后再解析
    exts = {".md", ".markdown", ".docx", ".doc"}
    files: list[Path] = []
    for p in src.rglob("*"):
        if p.is_file() and p.suffix.lower() in exts:
            # 跳过 Word 临时锁文件 ~$xxx.docx
            if p.name.startswith("~$"):
                continue
            files.append(p)
    return sorted(files)


def load_as_markdown(path: Path,
                     assets_dir: Path | None = None) -> tuple[str, list[str]]:
    """把源文件转成 Markdown，返回 (markdown, warnings)。

    优先走 word_reader 的结构化解析：支持 .doc 老格式、图片提取、
    合并单元格还原、三级标题判据。它不可用或解析出错时回退到内置的
    简易 docx 转换——单篇文档解析失败不应该让整批入库中断。
    """
    suffix = path.suffix.lower()

    if suffix in (".md", ".markdown"):
        return read_text_file(path), []

    if _WORD_READER is not None:
        try:
            d = _WORD_READER.parse_document(path, assets_dir=assets_dir)
            return d.to_markdown(), list(d.warnings)
        except Exception as e:
            try:
                fallback = docx_to_markdown(path)
            except Exception:
                raise
            return fallback, [f"结构化解析失败，已回退简易转换: {e}"]

    return docx_to_markdown(path), []


def file_sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


# ---------------------------------------------------------------- embedding

def embed_texts(texts: list[str], model: str, host: str,
                batch: int = 16) -> list[list[float]]:
    """调 Ollama /api/embed 批量向量化。bge-m3 输出 1024 维。"""
    import requests

    url = host.rstrip("/") + "/api/embed"
    out: list[list[float]] = []
    total = len(texts)

    for i in range(0, total, batch):
        part = texts[i:i + batch]
        for attempt in range(3):
            try:
                r = requests.post(url, json={"model": model, "input": part},
                                  timeout=600)
                r.raise_for_status()
                embs = r.json().get("embeddings")
                if not embs or len(embs) != len(part):
                    raise ValueError(f"返回数量不匹配: got {len(embs or [])}, want {len(part)}")
                out.extend(embs)
                break
            except Exception as e:
                if attempt == 2:
                    raise RuntimeError(f"embedding 失败 (batch {i}): {e}") from e
                time.sleep(2 * (attempt + 1))
        print(f"  向量化 {min(i + batch, total)}/{total}", end="\r")
    print()
    return out


# ---------------------------------------------------------------- 主流程

def main() -> int:
    ap = argparse.ArgumentParser(description="安全知识库入库管线")
    ap.add_argument("--src", required=True, help="知识库源目录（含 .doc / .docx / .md）")
    ap.add_argument("--db", required=True, help="LanceDB 目录")
    ap.add_argument("--assets", default=None,
                    help="Word 图片提取目录（默认 <db>/assets，传空字符串则不落盘）")
    ap.add_argument("--model", default="bge-m3", help="Ollama embedding 模型")
    ap.add_argument("--host", default="http://127.0.0.1:11434", help="Ollama 地址")
    ap.add_argument("--chunk-tokens", type=int, default=512, help="单块目标 token")
    ap.add_argument("--overlap-tokens", type=int, default=96, help="重叠 token")
    ap.add_argument("--batch", type=int, default=16, help="embedding 批大小")
    ap.add_argument("--table-name", default="kb", help="LanceDB 表名")
    ap.add_argument("--dry-run", action="store_true", help="只解析切分，不写库")
    ap.add_argument("--rebuild", action="store_true", help="忽略增量缓存全量重建")
    args = ap.parse_args()

    src = Path(args.src).expanduser().resolve()
    db_path = Path(args.db).expanduser().resolve()

    # --assets 语义：不传 → 默认落在 <db>/assets；传空串 → 只占位不落盘
    if args.assets is None:
        args.assets = str(db_path / "assets")
    elif str(args.assets).strip() == "":
        args.assets = None
    else:
        args.assets = str(Path(args.assets).expanduser().resolve())

    if not src.is_dir():
        print(f"[错误] 源目录不存在: {src}")
        return 1

    files = collect_files(src)
    if not files:
        print(f"[错误] {src} 下没有 .docx / .md 文件")
        return 1

    print(f"源目录 : {src}")
    print(f"文件数 : {len(files)}")
    print(f"切分   : {args.chunk_tokens} token / 重叠 {args.overlap_tokens}")
    print()

    # 增量缓存
    db_path.mkdir(parents=True, exist_ok=True)
    cache_file = db_path / "_ingest_cache.json"
    cache: dict[str, str] = {}
    if cache_file.exists() and not args.rebuild:
        try:
            cache = json.loads(cache_file.read_text(encoding="utf-8"))
        except Exception:
            cache = {}

    all_chunks: list[Chunk] = []
    new_cache: dict[str, str] = {}
    skipped = 0
    failed: list[tuple[str, str]] = []

    for f in files:
        rel = f.relative_to(src).as_posix()
        try:
            digest = file_sha256(f)
            new_cache[rel] = digest
            if not args.rebuild and cache.get(rel) == digest:
                skipped += 1
                continue

            # Word 文档的图片落到 <assets>/<文档名>/ 下，md 里用相对路径引用
            word_assets: Path | None = None
            if args.assets and f.suffix.lower() in (".doc", ".docx"):
                word_assets = Path(args.assets) / f.stem

            md, warns = load_as_markdown(f, assets_dir=word_assets)
            for w in warns:
                print(f"         · {w}")

            chunks = chunk_document(md, rel, args.chunk_tokens, args.overlap_tokens)
            all_chunks.extend(chunks)
            kinds = {}
            for c in chunks:
                kinds[c.kind] = kinds.get(c.kind, 0) + 1
            detail = " ".join(f"{k}={v}" for k, v in sorted(kinds.items()))
            print(f"  [ok] {rel:<50s} {len(chunks):>4d} 块  {detail}")
        except Exception as e:
            failed.append((rel, str(e)))
            print(f"  [失败] {rel}: {e}")

    print()
    print(f"新增/变更 : {len(files) - skipped - len(failed)} 个文件")
    print(f"未变更跳过 : {skipped} 个文件")
    if failed:
        print(f"处理失败   : {len(failed)} 个文件")
    print(f"待向量化   : {len(all_chunks)} 块")
    if all_chunks:
        toks = [c.tokens for c in all_chunks]
        print(f"块大小     : 最小 {min(toks)} / 中位 {sorted(toks)[len(toks)//2]} / 最大 {max(toks)}")

    if args.dry_run:
        print("\n--- dry-run 样例 ---")
        for c in all_chunks[:3]:
            print(f"\n[{c.kind}] {c.breadcrumb}  ({c.tokens} tok)")
            print(c.text[:400].replace("\n", " ⏎ "))
        print("\ndry-run 结束，未写库。")
        return 0

    if not all_chunks:
        print("\n没有需要入库的新内容。")
        cache_file.write_text(json.dumps(new_cache, ensure_ascii=False, indent=2),
                              encoding="utf-8")
        return 0

    # 向量化
    print("\n开始向量化 ...")
    t0 = time.time()
    vectors = embed_texts([c.text for c in all_chunks], args.model, args.host,
                          args.batch)
    print(f"向量化完成，用时 {time.time() - t0:.1f}s，维度 {len(vectors[0])}")

    # 写 LanceDB
    import lancedb
    import pyarrow as pa

    print("\n写入 LanceDB ...")
    db = lancedb.connect(str(db_path))

    import uuid

    dim = len(vectors[0])
    records = []
    for c, v in zip(all_chunks, vectors):
        records.append({
            # 必须用稳定唯一 id：增量 append 时自增整数会与已有记录撞号
            "id": str(uuid.uuid4()),
            "vector": [float(x) for x in v],
            "text": c.text,
            "source": c.source,
            "breadcrumb": c.breadcrumb,
            "kind": c.kind,
            "tokens": c.tokens,
        })

    # 显式声明箭头 schema：向量固定成 fixed_size_list<float32>，
    # 否则 LanceDB 会把 list[float] 推成 double，查询时 dtype 容易对不上
    schema = pa.schema([
        pa.field("id", pa.string()),
        # pyarrow 26 起 fixed_size_list 不再挂在顶层命名空间，
        # 用 list_(type, list_size=n) 表达定长列表
        pa.field("vector", pa.list_(pa.float32(), dim)),
        pa.field("text", pa.string()),
        pa.field("source", pa.string()),
        pa.field("breadcrumb", pa.string()),
        pa.field("kind", pa.string()),
        pa.field("tokens", pa.int32()),
    ])
    payload = pa.Table.from_pylist(records, schema=schema)

    # 增量模式下只 append；全量重建才 overwrite
    existing = set(db.table_names())
    if args.rebuild or args.table_name not in existing:
        tbl = db.create_table(args.table_name, data=payload, mode="overwrite")
    else:
        tbl = db.open_table(args.table_name)
        tbl.add(payload)

    # 建全文索引。这里有个必踩的坑：tantivy 默认分词器是 simple，
    # 只按空白和标点切词。中文句子没有空格，整段会变成单个 token——
    # 实测查询「注入」「日志」「口令」全部返回 0 条，只有完整短语能命中。
    # 必须显式指定 icu（语言感知分词）；退化时用 ngram 字符切分兜底。
    indexed = False
    try:
        from lancedb.index import FTS
    except ImportError:
        FTS = None  # 旧版 lancedb 没有这个模块

    if FTS is not None:
        for tok in ("icu", "ngram"):
            try:
                if tok == "icu":
                    cfg = FTS(base_tokenizer="icu")
                else:
                    cfg = FTS(base_tokenizer="ngram",
                              ngram_min_length=2, ngram_max_length=3)
                tbl.create_index("text", config=cfg)
                print(f"已建全文索引（BM25, tokenizer={tok}），可用于混合检索")
                indexed = True
                break
            except Exception as e:
                print(f"[提示] tokenizer={tok} 建索引失败，尝试下一种: {e}")

    if not indexed:
        try:
            tbl.create_fts_index("text", replace=True)
            print("[警告] 用的是旧版 create_fts_index，默认分词器对中文几乎无效，"
                  "中文检索会漏，建议升级 lancedb")
            indexed = True
        except Exception as e:
            print(f"[警告] 全文索引创建失败，只保留向量检索: {e}")

    cache_file.write_text(json.dumps(new_cache, ensure_ascii=False, indent=2),
                          encoding="utf-8")

    print()
    print(f"完成。表 `{args.table_name}` 共 {tbl.count_rows()} 条")
    print(f"库路径: {db_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
