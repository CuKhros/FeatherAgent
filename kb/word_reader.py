#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Word 文档读取与结构化解析

    .docx / .doc  ->  ParsedDoc(blocks, images, warnings)

设计要点
--------
1. `.doc` 老二进制格式没有可靠的纯 Python 解析器，走「转换器回退链」：
   Word COM -> WPS COM -> LibreOffice -> antiword。
   全部失败才报错，并且错误信息直接告诉用户该怎么自救（另存为 .docx），
   而不是抛一个 OLE 相关的天书堆栈。

2. 标题识别不能只看 style name。实际文档里大量标题是「手动加粗 + 放大字号」
   直接格式化出来的，根本没用 Heading 样式。只认样式会漏掉一半目录结构。
   这里用三级判据，优先级从高到低：样式 > outlineLvl > 字号加粗启发式。

3. 表格按 OOXML 的 gridSpan / vMerge 重建网格。python-docx 的 row.cells
   会把合并单元格重复返回，直接遍历会导致横向合并的内容在相邻格重复出现、
   纵向合并的内容整列翻倍。必须读原始 tcPr 才能还原。

4. 图片从 relationship 提取并落盘到 assets/<doc>/，同时记录它在文档中的
   位置、原始尺寸和 rId。Knowledge base 里截图和架构图往往承载关键信息，
   丢掉图片等于丢掉内容。

5. 单点失败一律降级为 warning 继续。知识库入库最怕的是一张坏图、一个畸形
   表格把整篇文档搞挂，进而让整批 200 份文档中断在第 3 份。

用法
----
    from word_reader import parse_document

    doc = parse_document("D:/kb/等保要求.docx")
    print(doc.title, len(doc.blocks))
    md = doc.to_markdown()
"""

from __future__ import annotations

import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterator

# Windows 控制台默认 GBK，中文会炸
try:
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
except Exception:
    pass


# ---------------------------------------------------------------- 数据结构

BLOCK_HEADING = "heading"
BLOCK_PARAGRAPH = "paragraph"
BLOCK_TABLE = "table"
BLOCK_IMAGE = "image"
BLOCK_LIST = "list"
BLOCK_QUOTE = "quote"
BLOCK_CODE = "code"


@dataclass
class Block:
    """文档中的一个结构块。kind 决定渲染方式，meta 承载图片路径等附加信息。"""

    kind: str
    text: str = ""
    level: int = 0
    meta: dict[str, Any] = field(default_factory=dict)


@dataclass
class ParsedDoc:
    source: str
    title: str = ""
    blocks: list[Block] = field(default_factory=list)
    images: list[dict[str, Any]] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    converter: str = ""          # 实际使用的解析后端，docx 直读时为 "python-docx"
    stats: dict[str, Any] = field(default_factory=dict)

    def to_markdown(self) -> str:
        """渲染成 Markdown。标题层级、表格、图片位置全部保持原样顺序。"""
        out: list[str] = []
        for b in self.blocks:
            if b.kind == BLOCK_HEADING:
                out.append("")
                out.append("#" * max(1, min(b.level, 6)) + " " + b.text)
                out.append("")
            elif b.kind == BLOCK_TABLE:
                out.append("")
                out.append(b.text)
                out.append("")
            elif b.kind == BLOCK_IMAGE:
                alt = b.meta.get("alt") or "image"
                rel = b.meta.get("rel_path", "")
                width = b.meta.get("width_px")
                suffix = f'{{width={width}px}}' if width else ""
                out.append("")
                out.append(f"![{alt}]({rel}){suffix}")
                out.append("")
            elif b.kind == BLOCK_LIST:
                out.append(b.text)
            elif b.kind == BLOCK_QUOTE:
                out.append("")
                for line in b.text.splitlines():
                    out.append("> " + line)
                out.append("")
            elif b.kind == BLOCK_CODE:
                out.append("")
                out.append("```")
                out.append(b.text)
                out.append("```")
                out.append("")
            else:
                out.append("")
                out.append(b.text)
                out.append("")

        md = "\n".join(out)
        md = re.sub(r"\n{3,}", "\n\n", md)
        return md.strip()

    def summary(self) -> dict[str, Any]:
        """给预览界面用的轻量摘要，避免把整篇正文塞进列表接口。"""
        counts = Counter(b.kind for b in self.blocks)
        return {
            "source": self.source,
            "title": self.title,
            "converter": self.converter,
            "blocks": len(self.blocks),
            "headings": counts.get(BLOCK_HEADING, 0),
            "paragraphs": counts.get(BLOCK_PARAGRAPH, 0),
            "tables": counts.get(BLOCK_TABLE, 0),
            "images": counts.get(BLOCK_IMAGE, 0),
            "lists": counts.get(BLOCK_LIST, 0),
            "warnings": len(self.warnings),
            **self.stats,
        }


# ---------------------------------------------------------------- .doc 转换回退链

def _run(cmd: list[str], timeout: int = 180) -> bool:
    """跑外部命令，吞掉输出，只看退出码。转换工具的噪音对用户没有价值。"""
    try:
        r = subprocess.run(
            cmd,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=timeout,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        return r.returncode == 0
    except (FileNotFoundError, subprocess.TimeoutExpired, OSError):
        return False


def _convert_via_com(src: Path, dst: Path) -> str | None:
    """用 Word / WPS 的 COM 接口另存为 docx。

    WPS 和 MS Office 注册的 ProgID 不同，WPS 有时也抢注 Word.Application，
    所以两个都试。任何一个抛异常就换下一个，不纠结。
    """
    try:
        import win32com.client as win32  # type: ignore
    except ImportError:
        return None

    for prog_id in ("Word.Application", "KWps.Application", "kwps.Application"):
        app = None
        try:
            app = win32.Dispatch(prog_id)
            app.Visible = False
            try:
                app.DisplayAlerts = 0
            except Exception:
                pass
            doc = app.Documents.Open(str(src), ReadOnly=True)
            try:
                # 16 = wdFormatDocumentDefault，现代 Word 下等价于 .docx
                doc.SaveAs2(str(dst), FileFormat=16)
            finally:
                doc.Close(False)
            if dst.exists() and dst.stat().st_size > 0:
                return f"COM:{prog_id}"
        except Exception:
            continue
        finally:
            if app is not None:
                try:
                    app.Quit()
                except Exception:
                    pass
    return None


def _convert_via_libreoffice(src: Path, dst: Path) -> str | None:
    """LibreOffice headless 转换。跨平台，不依赖 Office 安装。"""
    exe = None
    for name in ("soffice", "libreoffice", "soffice.exe"):
        found = shutil.which(name)
        if found:
            exe = found
            break
    if not exe:
        # Windows 上常见的非 PATH 安装位置
        for candidate in (
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ):
            if Path(candidate).exists():
                exe = candidate
                break
    if not exe:
        return None

    outdir = dst.parent
    ok = _run([exe, "--headless", "--convert-to", "docx", "--outdir",
               str(outdir), str(src)], timeout=180)
    if not ok:
        return None
    produced = outdir / (src.stem + ".docx")
    if produced.exists() and produced != dst:
        try:
            produced.replace(dst)
        except OSError:
            return None
    if dst.exists() and dst.stat().st_size > 0:
        return "LibreOffice"
    return None


def _convert_via_antiword(src: Path) -> str | None:
    """antiword 只能抽纯文本，格式全丢。仅作为最后一道兜底，聊胜于无。"""
    exe = shutil.which("antiword")
    if not exe:
        return None
    try:
        r = subprocess.run([exe, str(src)], capture_output=True, timeout=60)
        if r.returncode == 0 and r.stdout.strip():
            return r.stdout.decode("utf-8", errors="replace")
    except (subprocess.TimeoutExpired, OSError):
        return None
    return None


def _doc_to_docx(src: Path, workdir: Path) -> tuple[Path | None, str, str | None]:
    """把 .doc 转成 .docx。返回 (转换后路径, 使用的后端, 错误说明)。"""
    dst = workdir / (src.stem + "__converted.docx")

    backend = _convert_via_com(src, dst)
    if backend:
        return dst, backend, None

    backend = _convert_via_libreoffice(src, dst)
    if backend:
        return dst, backend, None

    text = _convert_via_antiword(src)
    if text:
        # 用假 docx 走不通，直接把纯文本包起来交给上层处理
        return None, "antiword", text

    return None, "", (
        "无法解析 .doc 老格式：未找到可用的转换器。\n"
        "  解决办法（任选其一）：\n"
        "    1. 用 Word / WPS 打开该文件，另存为 .docx —— 最快，推荐\n"
        "    2. 安装 LibreOffice，程序会自动调用 soffice 转换\n"
        "    3. pip install pywin32，程序会尝试走 Word COM 接口"
    )


# ---------------------------------------------------------------- docx 解析

def _qn(tag: str):
    from docx.oxml.ns import qn
    return qn(tag)


# python-docx 的 nsmap 里没有 VML（urn:schemas-microsoft-com:vml）和
# Office 扩展命名空间，直接 qn("v:imagedata") 会抛 KeyError。
# .doc 经 Word 另存的 docx 里图片恰恰是 VML 格式，所以必须手动构造。
_VML_NS = "urn:schemas-microsoft-com:vml"


def _vml(tag: str) -> str:
    return f"{{{_VML_NS}}}{tag}"


def _rid(node) -> str | None:
    """读 relationship id。r 命名空间在 nsmap 里，但这里仍然做兜底。"""
    for attr in ('{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id',
                 '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}embed',
                 '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}link'):
        v = node.get(attr)
        if v:
            return v
    # 退化路径：属性名以 }id 结尾也算
    for k, v in node.attrib.items():
        if k.endswith("}id") and v:
            return v
    return None


def _iter_block_items(doc) -> Iterator[Any]:
    """按文档真实顺序遍历段落与表格。

    python-docx 的 doc.paragraphs 和 doc.tables 是两个独立列表，
    各自内部有序但互相之间丢了位置关系。必须直接遍历 body 的 XML 子节点，
    否则「表格插在第三节和第四节之间」这种顺序信息就没了。
    """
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


def _base_font_size(doc) -> float:
    """统计正文字号的众数，作为标题启发式判断的基准。

    按字符数加权而不是按段落数，因为正文段落通常比标题长得多，
    按段落数会被大量短标题拉偏。
    """
    sizes: Counter[float] = Counter()
    for p in doc.paragraphs:
        for r in p.runs:
            try:
                if r.font.size:
                    sizes[r.font.size.pt] += max(len(r.text), 1)
            except Exception:
                continue
    return sizes.most_common(1)[0][0] if sizes else 10.5


def _heading_level(par, base_size: float) -> int:
    """判定段落是否为标题，返回 1-6 级别，0 表示正文。

    三级判据，前一级命中就不看后面：
      1. 段落样式（Heading 1 / 标题 1）—— 最可靠
      2. outlineLvl —— 大纲级别，很多人用这个但不改样式
      3. 字号 + 加粗启发式 —— 兜底，条件刻意收紧，宁漏不错
    """
    text = par.text.strip()
    if not text:
        return 0

    # 1. 样式名
    try:
        name = (par.style.name or "").lower()
    except Exception:
        name = ""
    m = re.search(r"(?:heading|标题)\s*(\d)", name)
    if m:
        return max(1, min(int(m.group(1)), 6))
    if name in ("title", "标题"):
        return 1

    # 2. 大纲级别
    try:
        pPr = par._p.find(_qn("w:pPr"))
        ol = pPr.find(_qn("w:outlineLvl")) if pPr is not None else None
        if ol is not None:
            val = ol.get(_qn("w:val"))
            if val is not None and val.isdigit():
                return max(1, min(int(val) + 1, 6))
    except Exception:
        pass

    # 3. 编号深度 —— 技术文档里 "1." / "1.1" / "1.1.1" 是比字号可靠得多的
    #    层级信号。放在字号判断之前，避免「2. 日志审计」这种和「1. 账号」
    #    同级、但字号刚好落在下一档的标题被挂到错误父节点下面。
    try:
        sizes = [r.font.size.pt for r in par.runs if r.font.size]
    except Exception:
        sizes = []
    bold_runs = [r.font.bold for r in par.runs if r.font.bold is not None]
    is_bold = bool(bold_runs) and all(bold_runs)

    if is_bold and len(text) <= 40:
        m_num = re.match(r"^(\d+(?:\.\d+)*)\s*[\.、．\s]\s*\S", text)
        if m_num:
            depth = m_num.group(1).count(".") + 1
            return max(1, min(depth, 6))

    # 4. 字号 + 加粗启发式
    if len(text) > 80 or text.endswith(("。", "，", ",", ".", "；", ";")):
        return 0

    if not sizes:
        return 0
    biggest = max(sizes)

    if biggest >= base_size + 5:
        return 1
    if biggest >= base_size + 3:
        return 2
    if biggest >= base_size + 1.5 and is_bold:
        return 3
    # 「第X章」这类无编号加粗短句
    if is_bold and len(text) <= 30 and re.match(
        r"^(第?[一二三四五六七八九十百]+[章节条])[\s、\.．]", text
    ):
        return 3
    return 0


def _is_list_paragraph(par) -> tuple[bool, str]:
    """判断是否列表项，并推断有序/无序。返回 (是否列表, markdown 前缀)。"""
    # numPr 存在即说明挂了自动编号 → 有序
    try:
        pPr = par._p.find(_qn("w:pPr"))
        if pPr is not None and pPr.find(_qn("w:numPr")) is not None:
            return True, "- "   # 拿不到具体序号，统一用无序，避免序号全变成 1
    except Exception:
        pass

    try:
        name = (par.style.name or "").lower()
    except Exception:
        name = ""
    if "list" in name or "numbering" in name or "列表" in name:
        return True, "- "

    text = par.text.strip()
    if re.match(r"^[•·▪◦‣∙]\s*", text):
        return True, "- "
    if re.match(r"^\d+[\.\)、]\s+", text):
        return True, "1. "
    return False, ""


def _cell_text(tc, table) -> str:
    """取单元格文本。单元格里可能有多个段落甚至嵌套表格。"""
    from docx.table import _Cell

    try:
        cell = _Cell(tc, table)
    except Exception:
        return ""
    parts: list[str] = []
    for p in cell.paragraphs:
        t = p.text.strip()
        if t:
            parts.append(t)
    return " ".join(parts)


def _table_to_md(table, warnings: list[str]) -> str:
    """按 OOXML 的 gridSpan / vMerge 重建网格后渲染成 Markdown 表格。

    python-docx 的 table.rows[i].cells 对合并单元格会重复返回同一个 cell，
    直接遍历会造成：横向合并的内容在每格重复一遍；纵向合并的内容整列翻倍。
    所以这里绕开封装，直接读 tr / tc / tcPr。
    """
    tbl = table._tbl
    grid: list[list[dict[str, Any]]] = []

    for tr in tbl.findall(_qn("w:tr")):
        row: list[dict[str, Any]] = []
        for tc in tr.findall(_qn("w:tc")):
            span = 1
            v_continue = False
            tcPr = tc.find(_qn("w:tcPr"))
            if tcPr is not None:
                gs = tcPr.find(_qn("w:gridSpan"))
                if gs is not None:
                    try:
                        span = max(1, int(gs.get(_qn("w:val")) or 1))
                    except (TypeError, ValueError):
                        span = 1
                vm = tcPr.find(_qn("w:vMerge"))
                if vm is not None:
                    # 有 w:vMerge 且无 val 或 val=continue → 该格是上方单元格的延续
                    v_continue = (vm.get(_qn("w:val")) or "continue") == "continue"
            text = "" if v_continue else _cell_text(tc, table)
            row.append({"text": text, "span": span, "v_continue": v_continue})
        if row:
            grid.append(row)

    if not grid:
        warnings.append("发现一个空表格，已跳过")
        return ""

    # 展开横向合并：内容留在第一格，其余补空占位
    expanded: list[list[str]] = []
    for row in grid:
        cells: list[str] = []
        for c in row:
            cells.append(c["text"])
            for _ in range(c["span"] - 1):
                cells.append("")
        expanded.append(cells)

    width = max(len(r) for r in expanded)
    for r in expanded:
        r.extend([""] * (width - len(r)))

    def esc(s: str) -> str:
        return s.replace("|", "\\|").replace("\n", " ").strip()

    # Word 里很常见的结构：表格第一行是一个跨全表合并的标题行，
    # 第二行才是真正的列名。直接拿第一行当表头会让所有列错位一格，
    # 所以把这种全宽合并行单独提出来做 caption。
    caption = ""
    body = expanded
    if len(grid[0]) == 1 and grid[0][0]["span"] >= width and expanded[0][0].strip():
        caption = expanded[0][0].strip()
        body = expanded[1:]

    if not body:
        return f"**{esc(caption)}**" if caption else ""

    header = [esc(c) for c in body[0]]
    lines = [
        "| " + " | ".join(header) + " |",
        "| " + " | ".join(["---"] * width) + " |",
    ]
    for r in body[1:]:
        lines.append("| " + " | ".join(esc(c) for c in r) + " |")

    text = "\n".join(lines)
    if caption:
        text = f"**{esc(caption)}**\n\n{text}"
    return text


def _paragraph_images(par) -> list[str]:
    """返回段落中所有图片的 rId。

    要同时覆盖两套图形格式，否则会漏图：
      · DrawingML  <w:drawing> 里嵌 <a:blip r:embed="rIdN">   —— 现代 .docx
      · VML        <w:pict>    里嵌 <v:imagedata r:id="rIdN">  —— .doc 兼容模式、
                                                                老版本 Word 粘贴的图片
    .doc 经 Word 另存为 .docx 时，图片默认仍是 VML，只认 a:blip 会数出 0 张图。
    """
    rids: list[str] = []

    try:
        for blip in par._p.findall(".//" + _qn("a:blip")):
            rid = blip.get(_qn("r:embed")) or blip.get(_qn("r:link"))
            if not rid:
                rid = _rid(blip)
            if rid:
                rids.append(rid)
    except Exception:
        pass

    try:
        for img in par._p.findall(".//" + _vml("imagedata")):
            rid = _rid(img)
            if rid:
                rids.append(rid)
    except Exception:
        pass

    # 去重但保持顺序（同一段落里 VML 和 DrawingML 同时存在的情况很少，但不排除）
    seen: set[str] = set()
    out: list[str] = []
    for r in rids:
        if r not in seen:
            seen.add(r)
            out.append(r)
    return out


def _image_extent(par) -> tuple[int, int]:
    """取图片显示尺寸（像素）。DrawingML 用 wp:extent，VML 用 style 里的 pt。"""
    # DrawingML：EMU 转像素，1 px = 9525 EMU (96 DPI)
    try:
        ext = par._p.find(".//" + _qn("wp:extent"))
        if ext is not None:
            cx = int(ext.get("cx") or 0)
            cy = int(ext.get("cy") or 0)
            if cx or cy:
                return cx // 9525, cy // 9525
    except Exception:
        pass

    # VML：width:216pt;height:108pt
    try:
        shape = par._p.find(".//" + _vml("shape"))
        if shape is not None:
            style = shape.get("style") or ""
            mw = re.search(r"width:\s*([\d.]+)pt", style)
            mh = re.search(r"height:\s*([\d.]+)pt", style)
            if mw and mh:
                return (int(float(mw.group(1)) * 96 / 72),
                        int(float(mh.group(1)) * 96 / 72))
    except Exception:
        pass

    return 0, 0


def _save_image(part, assets_dir: Path, index: int) -> tuple[str, int]:
    """把图片 part 落盘，返回 (文件名, 字节数)。"""
    suffix = Path(str(part.partname)).suffix or ".png"
    fname = f"image_{index:03d}{suffix}"
    assets_dir.mkdir(parents=True, exist_ok=True)
    blob = part.blob
    (assets_dir / fname).write_bytes(blob)
    return fname, len(blob)


def _parse_docx(path: Path, assets_dir: Path | None,
                name_hint: str | None = None) -> ParsedDoc:
    """解析 docx。

    name_hint 用于覆盖 path.stem：.doc 会先转成 <原名>__converted.docx 的临时文件，
    如果直接拿临时文件名当标题和图片目录名，输出里就会出现 "__converted" 这种
    内部实现细节，而且和调用方实际落盘的目录对不上。
    """
    from docx import Document
    from docx.table import Table

    doc_name = name_hint or path.stem
    doc = Document(str(path))
    parsed = ParsedDoc(source=str(path), converter="python-docx")
    parsed.title = doc_name

    base_size = _base_font_size(doc)
    rels = doc.part.rels
    image_cache: dict[str, str] = {}   # rId -> 相对路径，同一图多处引用只存一份
    img_index = 0

    try:
        core_title = doc.core_properties.title
        if core_title and core_title.strip():
            parsed.title = core_title.strip()
    except Exception:
        pass

    for block in _iter_block_items(doc):
        try:
            if isinstance(block, Table):
                md = _table_to_md(block, parsed.warnings)
                if md:
                    parsed.blocks.append(Block(BLOCK_TABLE, md))
                continue

            par = block

            # 图片先于文本判断：图片所在段落常常没有文字
            for rid in _paragraph_images(par):
                if rid in image_cache:
                    rel = image_cache[rid]
                    w, h = _image_extent(par)
                    parsed.blocks.append(Block(
                        BLOCK_IMAGE, meta={"rel_path": rel, "alt": "image",
                                           "width_px": w, "height_px": h}))
                    continue
                try:
                    rel_obj = rels.get(rid)
                    if rel_obj is None or "image" not in rel_obj.reltype:
                        continue
                    img_index += 1
                    if assets_dir is None:
                        # 不落盘也要占位，保证块顺序和统计正确
                        rel = f"assets/{doc_name}/image_{img_index:03d}"
                        parsed.images.append({"rel_path": rel, "inline": False})
                    else:
                        fname, size = _save_image(rel_obj.target_part, assets_dir, img_index)
                        rel = f"{doc_name}/{fname}"
                        parsed.images.append({
                            "rel_path": rel,
                            "file": str(assets_dir / fname),
                            "bytes": size,
                        })
                    image_cache[rid] = rel
                    w, h = _image_extent(par)
                    parsed.blocks.append(Block(
                        BLOCK_IMAGE, meta={"rel_path": rel, "alt": f"图 {img_index}",
                                           "width_px": w, "height_px": h}))
                except Exception as e:
                    parsed.warnings.append(f"图片 {rid} 提取失败: {e}")

            text = par.text.strip()
            if not text:
                continue

            # 文档主标题（Title 样式）：内容已经进 parsed.title，
            # 再作为正文块渲染会和页头的标题重复一遍。
            try:
                sname = (par.style.name or "").lower()
            except Exception:
                sname = ""
            if sname == "title" and not parsed.blocks:
                if not parsed.title or parsed.title == doc_name:
                    parsed.title = text
                continue

            level = _heading_level(par, base_size)
            if level > 0:
                parsed.blocks.append(Block(BLOCK_HEADING, text, level=level))
                continue

            is_list, prefix = _is_list_paragraph(par)
            if is_list:
                indent = ""
                try:
                    li = par.paragraph_format.left_indent
                    if li is not None and li.pt > 0:
                        indent = "  " * min(int(li.pt // 18), 4)
                except Exception:
                    pass
                # 已经带了项目符号的文本要剥掉原符号，避免「- • 内容」
                cleaned = re.sub(r"^[•·▪◦‣∙\-]\s*", "", text)
                parsed.blocks.append(Block(BLOCK_LIST, indent + prefix + cleaned))
                continue

            # 代码/引用样式
            if "quote" in sname or "引用" in sname:
                parsed.blocks.append(Block(BLOCK_QUOTE, text))
                continue
            if "code" in sname or "代码" in sname:
                parsed.blocks.append(Block(BLOCK_CODE, text))
                continue

            parsed.blocks.append(Block(BLOCK_PARAGRAPH, text))

        except Exception as e:
            parsed.warnings.append(f"块解析失败（已跳过）: {e}")

    parsed.stats = {
        "base_font_pt": round(base_size, 1),
        "source_bytes": path.stat().st_size,
    }
    return parsed


# ---------------------------------------------------------------- 对外入口

def parse_document(path: str | os.PathLike, assets_dir: str | os.PathLike | None = None) -> ParsedDoc:
    """解析 .docx / .doc，返回结构化结果。

    assets_dir 给出时图片会落盘到该目录（一般传 output/assets/<文档名>/），
    为 None 时只占位不写磁盘，适合只需要文本的场景。
    """
    p = Path(path).expanduser().resolve()
    if not p.exists():
        raise FileNotFoundError(f"文件不存在: {p}")

    assets = Path(assets_dir).resolve() if assets_dir else None
    suffix = p.suffix.lower()

    if suffix == ".docx":
        return _parse_docx(p, assets, name_hint=p.stem)

    if suffix == ".doc":
        workdir = Path(tempfile.mkdtemp(prefix="feather_doc_"))
        try:
            converted, backend, text_or_err = _doc_to_docx(p, workdir)

            if converted is not None:
                parsed = _parse_docx(converted, assets, name_hint=p.stem)
                parsed.source = str(p)
                parsed.converter = backend
                parsed.title = parsed.title or p.stem
                parsed.warnings.append(
                    f"原文件为 .doc 老格式，已经由 {backend} 转换为 .docx 后解析")
                return parsed

            if backend == "antiword":
                # 只有纯文本，能拿到内容但丢格式，明确告知用户
                parsed = ParsedDoc(source=str(p), title=p.stem, converter="antiword")
                for line in (text_or_err or "").splitlines():
                    t = line.strip()
                    if t:
                        parsed.blocks.append(Block(BLOCK_PARAGRAPH, t))
                parsed.warnings.append(
                    "仅用 antiword 提取了纯文本，标题层级、表格和图片全部丢失。"
                    "如需完整结构请用 Word 另存为 .docx")
                return parsed

            raise RuntimeError(text_or_err or "未知的 .doc 解析失败")
        finally:
            shutil.rmtree(workdir, ignore_errors=True)

    raise ValueError(f"不支持的文件类型: {suffix}（仅支持 .doc / .docx）")


def supported_extensions() -> tuple[str, ...]:
    return (".doc", ".docx")


# ---------------------------------------------------------------- 自检

def _selftest(paths: list[str]) -> int:
    """开发期自检：打印每份文档的结构统计和首段预览。"""
    if not paths:
        print("用法: python word_reader.py <文件1.docx> [文件2.doc ...]")
        return 1

    fail = 0
    for raw in paths:
        print("=" * 70)
        print(f"文件: {raw}")
        try:
            doc = parse_document(raw, assets_dir=Path("./_selftest_assets"))
        except Exception as e:
            print(f"  [失败] {e}")
            fail += 1
            continue

        s = doc.summary()
        print(f"  标题   : {doc.title}")
        print(f"  后端   : {doc.converter}")
        print(f"  块数   : {s['blocks']}  (标题 {s['headings']} / 正文 {s['paragraphs']}"
              f" / 表格 {s['tables']} / 图片 {s['images']} / 列表 {s['lists']})")
        print(f"  正文字号: {s.get('base_font_pt')} pt")
        if doc.warnings:
            print("  警告:")
            for w in doc.warnings:
                print(f"    - {w}")

        md = doc.to_markdown()
        print(f"  Markdown 长度: {len(md)} 字符")
        print("  --- 前 500 字符 ---")
        print(md[:500])
        print()

    return 0 if fail == 0 else 2


if __name__ == "__main__":
    sys.exit(_selftest(sys.argv[1:]))
