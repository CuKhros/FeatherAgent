#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
结构化文档导出

    ParsedDoc  ->  Markdown / HTML / DOCX

设计要点
--------
1. HTML 直接按 Block 渲染，不把 Markdown 再喂给渲染器。
   原因是我们已经知道每个块的真实类型（标题几级、是不是表格、图片多大），
   再转成 Markdown 字符串再解析回来，等于把结构化信息丢掉又重新猜一遍，
   猜错了还查不出来。块类型直接映射成标签，零信息损失。

2. 导出的 HTML 是单文件、样式内联，没有外部依赖。
   安全比赛的演示环境经常是断网内网，引用 CDN 字体或 CSS 会直接白屏。

3. 视觉语言用 Google Material 3 的明亮分层体系：大圆角、柔和分层阴影、
   Google 蓝主色、表面色分层（surface / surface-container / surface-high）。
   所谓 Luminous 的观感来自三件事——大量留白、低对比的分层表面、以及
   唯一一处高饱和蓝作为视觉锚点。克制使用强调色，页面才有"透亮"的感觉。

4. 导出 DOCX 时表格按行列重建，不用 Markdown 文本硬塞。
   Word 里一行带竖线的纯文本不叫表格，评审看一眼就知道是拼凑的。

用法
----
    from word_reader import parse_document
    from exporter import export

    doc = parse_document("规范.docx")
    export(doc, "out", formats=("md", "html", "docx"))
"""

from __future__ import annotations

import html
import re
from pathlib import Path
from typing import Iterable

from word_reader import (
    BLOCK_CODE,
    BLOCK_HEADING,
    BLOCK_IMAGE,
    BLOCK_LIST,
    BLOCK_PARAGRAPH,
    BLOCK_QUOTE,
    BLOCK_TABLE,
    ParsedDoc,
)


# ---------------------------------------------------------------- Markdown 表格解析

def _split_md_row(line: str) -> list[str]:
    """切分 Markdown 表格行。要处理好被转义的竖线 \\| 和行内代码里的竖线。"""
    line = line.strip()
    if line.startswith("|"):
        line = line[1:]
    if line.endswith("|"):
        line = line[:-1]

    cells: list[str] = []
    buf: list[str] = []
    escaped = False
    for ch in line:
        if escaped:
            buf.append(ch)
            escaped = False
        elif ch == "\\":
            escaped = True
        elif ch == "|":
            cells.append("".join(buf).strip())
            buf = []
        else:
            buf.append(ch)
    cells.append("".join(buf).strip())
    return cells


def parse_md_table(md: str) -> tuple[list[str], list[list[str]]]:
    """把 Markdown 表格还原成 (表头, 数据行)。用于导出 HTML / DOCX。"""
    lines = [l for l in md.splitlines() if l.strip().startswith("|")]
    if not lines:
        return [], []

    header = _split_md_row(lines[0])
    body_start = 1
    # 第二行是分隔行 |---|---|，跳过
    if len(lines) > 1 and re.fullmatch(r"[\s\|:\-]+", lines[1].strip()):
        body_start = 2

    rows = [_split_md_row(l) for l in lines[body_start:]]
    width = len(header)
    for r in rows:
        if len(r) < width:
            r.extend([""] * (width - len(r)))
    return header, rows


# ---------------------------------------------------------------- HTML

def _render_table_html(md: str) -> str:
    header, rows = parse_md_table(md)
    if not header:
        return ""

    parts = ['<div class="kb-table-wrap"><table class="kb-table">']
    parts.append("<thead><tr>")
    for h in header:
        parts.append(f"<th>{html.escape(h)}</th>")
    parts.append("</tr></thead><tbody>")
    for r in rows:
        parts.append("<tr>")
        for c in r:
            parts.append(f"<td>{html.escape(c)}</td>")
        parts.append("</tr>")
    parts.append("</tbody></table></div>")
    return "".join(parts)


def render_blocks_html(doc: ParsedDoc, asset_prefix: str = "") -> str:
    """把 Block 列表渲染成正文 HTML 片段（不含 <html> 外壳）。

    asset_prefix 用于修正图片路径：ParsedDoc 里存的是相对于 assets 根的
    相对路径（如「文档名/image_001.png」），最终能不能显示取决于调用方
    把 assets 挂在哪个 URL 或目录下——静态导出是 "assets/"，预览服务是
    "/assets/"。让调用方决定，比在这里猜路径可靠。
    """
    out: list[str] = []
    list_open = False

    def close_list() -> None:
        nonlocal list_open
        if list_open:
            out.append("</ul>")
            list_open = False

    for b in doc.blocks:
        if b.kind != BLOCK_LIST:
            close_list()

        if b.kind == BLOCK_HEADING:
            lv = max(1, min(b.level, 6))
            anchor = html.escape(b.text, quote=True)
            out.append(f'<h{lv} class="kb-h kb-h{lv}" id="{anchor}">'
                       f"{html.escape(b.text)}</h{lv}>")

        elif b.kind == BLOCK_PARAGRAPH:
            out.append(f'<p class="kb-p">{html.escape(b.text)}</p>')

        elif b.kind == BLOCK_LIST:
            if not list_open:
                out.append('<ul class="kb-list">')
                list_open = True
            item = re.sub(r"^\s*-\s*", "", b.text)
            out.append(f"<li>{html.escape(item)}</li>")

        elif b.kind == BLOCK_TABLE:
            out.append(_render_table_html(b.text))

        elif b.kind == BLOCK_IMAGE:
            raw_rel = b.meta.get("rel_path", "")
            rel = html.escape(f"{asset_prefix}{raw_rel}" if raw_rel else "", quote=True)
            alt = html.escape(b.meta.get("alt", "image"), quote=True)
            w = b.meta.get("width_px") or 0
            style = f' style="max-width:{w}px"' if w else ""
            if rel:
                out.append(
                    f'<figure class="kb-figure"><img src="{rel}" alt="{alt}"{style} loading="lazy">'
                    f'<figcaption>{alt}</figcaption></figure>')

        elif b.kind == BLOCK_QUOTE:
            body = "<br>".join(html.escape(l) for l in b.text.splitlines())
            out.append(f'<blockquote class="kb-quote">{body}</blockquote>')

        elif b.kind == BLOCK_CODE:
            out.append(f'<pre class="kb-code"><code>{html.escape(b.text)}</code></pre>')

        else:
            out.append(f'<p class="kb-p">{html.escape(b.text)}</p>')

    close_list()
    return "\n".join(out)


# Luminous 风格：分层表面 + 大圆角 + 柔和阴影 + 单一蓝色锚点
_HTML_SHELL = """<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
:root {{
  --surface:        #ffffff;
  --surface-dim:    #f8fafd;
  --surface-cont:   #eef3fb;
  --surface-high:   #e3ecf9;
  --on-surface:     #1f1f1f;
  --on-surface-var: #5f6368;
  --outline:        #dadce0;
  --primary:        #1a73e8;
  --primary-cont:   #e8f0fe;
  --radius-xl:      28px;
  --radius-lg:      20px;
  --radius-md:      12px;
  --shadow-1:       0 1px 2px rgba(60,64,67,.08), 0 1px 3px 1px rgba(60,64,67,.06);
  --shadow-2:       0 1px 3px rgba(60,64,67,.10), 0 4px 12px 2px rgba(60,64,67,.08);
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  padding: 48px 24px 96px;
  background: var(--surface-dim);
  color: var(--on-surface);
  font-family: -apple-system, "Segoe UI", "Google Sans", Roboto,
               "PingFang SC", "Microsoft YaHei", sans-serif;
  font-size: 15px;
  line-height: 1.75;
  -webkit-font-smoothing: antialiased;
}}
.sheet {{
  max-width: 860px;
  margin: 0 auto;
  background: var(--surface);
  border-radius: var(--radius-xl);
  box-shadow: var(--shadow-2);
  padding: 56px 64px 72px;
}}
.doc-head {{
  border-bottom: 1px solid var(--outline);
  padding-bottom: 28px;
  margin-bottom: 40px;
}}
.doc-title {{
  margin: 0 0 12px;
  font-size: 34px;
  font-weight: 500;
  letter-spacing: -.5px;
  line-height: 1.25;
}}
.doc-meta {{
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  font-size: 13px;
  color: var(--on-surface-var);
}}
.pill {{
  background: var(--surface-cont);
  border-radius: 999px;
  padding: 4px 14px;
  font-size: 12.5px;
}}
.pill.accent {{ background: var(--primary-cont); color: var(--primary); }}
.kb-h {{ font-weight: 500; line-height: 1.35; scroll-margin-top: 24px; }}
.kb-h1 {{ font-size: 26px; margin: 44px 0 16px; }}
.kb-h2 {{ font-size: 21px; margin: 36px 0 14px; }}
.kb-h3 {{ font-size: 17.5px; margin: 28px 0 10px; }}
.kb-h4, .kb-h5, .kb-h6 {{ font-size: 15.5px; margin: 22px 0 8px; }}
.kb-h1:first-child, .kb-h2:first-child {{ margin-top: 0; }}
.kb-p {{ margin: 0 0 14px; }}
.kb-list {{ margin: 0 0 16px; padding-left: 24px; }}
.kb-list li {{ margin-bottom: 6px; }}
.kb-quote {{
  margin: 20px 0;
  padding: 14px 22px;
  border-left: 3px solid var(--primary);
  background: var(--surface-dim);
  border-radius: 0 var(--radius-md) var(--radius-md) 0;
  color: var(--on-surface-var);
}}
.kb-code {{
  background: var(--surface-cont);
  border-radius: var(--radius-md);
  padding: 18px 20px;
  overflow-x: auto;
  font-family: "Cascadia Code", Consolas, "SF Mono", monospace;
  font-size: 13px;
  line-height: 1.6;
}}
.kb-table-wrap {{
  margin: 22px 0 28px;
  overflow-x: auto;
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-1);
}}
.kb-table {{
  width: 100%;
  border-collapse: collapse;
  font-size: 14px;
  background: var(--surface);
}}
.kb-table th {{
  background: var(--surface-cont);
  font-weight: 500;
  text-align: left;
  padding: 13px 18px;
  white-space: nowrap;
}}
.kb-table td {{
  padding: 12px 18px;
  border-top: 1px solid var(--outline);
  vertical-align: top;
}}
.kb-table tbody tr:hover {{ background: var(--surface-dim); }}
.kb-figure {{
  margin: 26px 0;
  text-align: center;
}}
.kb-figure img {{
  max-width: 100%;
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-1);
}}
.kb-figure figcaption {{
  margin-top: 10px;
  font-size: 12.5px;
  color: var(--on-surface-var);
}}
.warn-box {{
  margin: 32px 0 0;
  padding: 18px 22px;
  background: #fef7e0;
  border-radius: var(--radius-md);
  font-size: 13px;
  color: #7a5b00;
}}
.warn-box b {{ font-weight: 500; }}
@media (max-width: 640px) {{
  body {{ padding: 16px 12px 48px; }}
  .sheet {{ padding: 28px 20px 40px; border-radius: var(--radius-lg); }}
  .doc-title {{ font-size: 24px; }}
}}
@media print {{
  body {{ background: #fff; padding: 0; }}
  .sheet {{ box-shadow: none; border-radius: 0; padding: 0; max-width: none; }}
}}
</style>
</head>
<body>
<div class="sheet">
  <header class="doc-head">
    <h1 class="doc-title">{title}</h1>
    <div class="doc-meta">
      <span class="pill accent">{converter}</span>
      <span class="pill">{blocks} 个结构块</span>
      <span class="pill">{tables} 张表格</span>
      <span class="pill">{images} 张图片</span>
      <span class="pill">{source}</span>
    </div>
  </header>
  <main>
{body}
  </main>
{warnings}
</div>
</body>
</html>
"""


def to_html(doc: ParsedDoc, asset_prefix: str = "assets/") -> str:
    """渲染完整 HTML 文档。asset_prefix 默认按 export() 的目录结构设置。"""
    counts = {k: 0 for k in ("table", "image")}
    for b in doc.blocks:
        if b.kind == BLOCK_TABLE:
            counts["table"] += 1
        elif b.kind == BLOCK_IMAGE:
            counts["image"] += 1

    warn_html = ""
    if doc.warnings:
        items = "".join(f"<div>· {html.escape(w)}</div>" for w in doc.warnings)
        warn_html = f'<div class="warn-box"><b>解析提示</b>{items}</div>'

    return _HTML_SHELL.format(
        title=html.escape(doc.title or Path(doc.source).stem),
        converter=html.escape(doc.converter or "unknown"),
        blocks=len(doc.blocks),
        tables=counts["table"],
        images=counts["image"],
        source=html.escape(Path(doc.source).name),
        body=render_blocks_html(doc, asset_prefix=asset_prefix),
        warnings=warn_html,
    )


# ---------------------------------------------------------------- DOCX

def to_docx(doc: ParsedDoc, out_path: Path) -> Path:
    """把结构化结果写回 Word。标题层级、表格、图片都按原结构重建。"""
    from docx import Document
    from docx.enum.text import WD_ALIGN_PARAGRAPH
    from docx.oxml.ns import qn
    from docx.shared import Pt

    out = Document()

    # 正文中文字体，避免导出后变成宋体或回退字体
    try:
        style = out.styles["Normal"]
        style.font.name = "Microsoft YaHei"
        style.font.size = Pt(10.5)
        style.element.rPr.rFonts.set(qn("w:eastAsia"), "Microsoft YaHei")
    except Exception:
        pass

    image_files = {img.get("rel_path"): img.get("file") for img in doc.images}

    for b in doc.blocks:
        if b.kind == BLOCK_HEADING:
            try:
                out.add_heading(b.text, level=max(1, min(b.level, 9)))
            except Exception:
                out.add_paragraph(b.text)

        elif b.kind == BLOCK_PARAGRAPH:
            out.add_paragraph(b.text)

        elif b.kind == BLOCK_LIST:
            item = re.sub(r"^\s*-\s*", "", b.text)
            try:
                out.add_paragraph(item, style="List Bullet")
            except Exception:
                out.add_paragraph("· " + item)

        elif b.kind == BLOCK_QUOTE:
            p = out.add_paragraph(b.text)
            p.paragraph_format.left_indent = Pt(18)
            for r in p.runs:
                r.italic = True

        elif b.kind == BLOCK_CODE:
            p = out.add_paragraph(b.text)
            for r in p.runs:
                r.font.name = "Consolas"
                r.font.size = Pt(9)

        elif b.kind == BLOCK_TABLE:
            header, rows = parse_md_table(b.text)
            if not header:
                continue
            try:
                table = out.add_table(rows=1, cols=len(header))
                table.style = "Table Grid"
                for i, h in enumerate(header):
                    cell = table.rows[0].cells[i]
                    cell.text = h
                    for p in cell.paragraphs:
                        for r in p.runs:
                            r.bold = True
                for r in rows:
                    cells = table.add_row().cells
                    for i, v in enumerate(r[: len(header)]):
                        cells[i].text = v
            except Exception:
                # 表格构建失败就降级成文本，别让整篇导出挂掉
                out.add_paragraph(b.text)

        elif b.kind == BLOCK_IMAGE:
            src = image_files.get(b.meta.get("rel_path"))
            if not src or not Path(src).exists():
                continue
            try:
                width_px = b.meta.get("width_px") or 0
                if width_px and width_px < 620:
                    from docx.shared import Inches
                    out.add_picture(src, width=Inches(width_px / 96))
                else:
                    out.add_picture(src)
                out.paragraphs[-1].alignment = WD_ALIGN_PARAGRAPH.CENTER
            except Exception:
                continue

        else:
            out.add_paragraph(b.text)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out.save(str(out_path))
    return out_path


# ---------------------------------------------------------------- 统一入口

def export(
    doc: ParsedDoc,
    out_dir: str | Path,
    formats: Iterable[str] = ("md", "html", "docx"),
    basename: str | None = None,
) -> dict[str, Path]:
    """导出到指定目录，返回 {格式: 路径}。

    单个格式失败不影响其它格式，失败原因挂在返回值里由调用方展示。
    """
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    name = basename or (doc.title or Path(doc.source).stem)
    # 文件名里的路径分隔符和 Windows 非法字符要清掉
    name = re.sub(r'[\\/:*?"<>|\r\n\t]', "_", name).strip() or "document"

    results: dict[str, Path] = {}

    for fmt in formats:
        fmt = fmt.lower()
        try:
            if fmt == "md":
                target = out_dir / f"{name}.md"
                target.write_text(doc.to_markdown(), encoding="utf-8")
                results["md"] = target
            elif fmt in ("html", "htm"):
                target = out_dir / f"{name}.html"
                target.write_text(to_html(doc), encoding="utf-8")
                results["html"] = target
            elif fmt == "docx":
                results["docx"] = to_docx(doc, out_dir / f"{name}.docx")
        except Exception as e:
            doc.warnings.append(f"导出 {fmt} 失败: {e}")

    return results


if __name__ == "__main__":
    import sys

    if len(sys.argv) < 2:
        print("用法: python exporter.py <文件.docx|doc> [输出目录]")
        sys.exit(1)

    from word_reader import parse_document

    src = sys.argv[1]
    out = sys.argv[2] if len(sys.argv) > 2 else "./_export"
    assets = Path(out) / "assets" / Path(src).stem

    d = parse_document(src, assets_dir=assets)
    paths = export(d, out)
    print(f"解析: {d.title}  ({d.converter})  {len(d.blocks)} 块")
    for k, v in paths.items():
        print(f"  {k:5s} -> {v}")
    for w in d.warnings:
        print(f"  [提示] {w}")
