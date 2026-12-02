#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
生成用于验证 word_reader 的测试文档。

刻意堆了几种真实文档里最常见的「坑」，用来确认解析器的判断是对的：
  1. 标准 Heading 样式标题          -> 应识别为 heading
  2. 手动加粗 + 放大字号的伪标题     -> 应被启发式识别为 heading
  3. 横向合并单元格                  -> 内容只出现一次，不重复
  4. 纵向合并单元格                  -> 不能整列翻倍
  5. 嵌入式图片                      -> 应提取落盘并保持位置
  6. 列表项                          -> 应渲染为 - 项
  7. 长段落（>80 字)                 -> 即使加粗也不该被误判成标题
"""

from __future__ import annotations

import struct
import zlib
from pathlib import Path

from docx import Document
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.shared import Inches, Pt


def make_png(path: Path, w: int = 320, h: int = 150) -> Path:
    """手写一张渐变 PNG，避免为了测试再装 Pillow。"""
    def chunk(tag: bytes, data: bytes) -> bytes:
        body = tag + data
        return (struct.pack(">I", len(data)) + body
                + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF))

    raw = bytearray()
    for y in range(h):
        raw.append(0)                       # 每行滤波器字节
        for x in range(w):
            r = 26 + (x * 90) // w
            g = 115 + (y * 90) // h
            b = 232
            raw += bytes((min(r, 255), min(g, 255), b))

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(bytes(raw), 9))
    png += chunk(b"IEND", b"")
    path.write_bytes(png)
    return path


def build(out_dir: Path) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    img = make_png(out_dir / "sample.png")

    doc = Document()

    # 文档属性里的标题，解析器应优先采用
    doc.core_properties.title = "安全加固规范 V2.1"
    doc.core_properties.author = "安全基线组"

    doc.add_heading("安全加固规范 V2.1", 0)

    doc.add_paragraph(
        "本规范适用于生产环境中的 Linux 与 Windows 主机，覆盖账号、日志、"
        "网络与服务四个维度。所有条目均为强制项，未通过项须在整改窗口内闭环。"
    )

    # ---- 1. 账号
    doc.add_heading("1. 账号与认证", level=1)
    doc.add_paragraph("所有生产环境账号必须启用强口令策略，禁止共享账号。")

    for item in (
        "口令长度不少于 12 位，包含大小写字母、数字与符号中的至少三类",
        "连续失败 5 次锁定 30 分钟，锁定事件须记录审计日志",
        "特权账号须启用双因素认证，禁止直接远程登录 root",
    ):
        doc.add_paragraph(item, style="List Bullet")

    # ---- 合并单元格表格
    table = doc.add_table(rows=4, cols=4)
    table.style = "Table Grid"

    hdr = table.rows[0].cells
    merged = hdr[0].merge(hdr[3])
    merged.text = "账号安全基线（横向合并表头）"

    data = [
        ("类别", "检查项", "基线值", "优先级"),
        ("口令", "最小长度", "12", "高"),
        ("锁定", "失败次数阈值", "5", "中"),
    ]
    for r, row in enumerate(data, start=1):
        for c, val in enumerate(row):
            table.cell(r, c).text = val

    # 纵向合并：第 1 列的第 2、3 行合并
    table.cell(1, 0).merge(table.cell(3, 0)).text = "口令策略"

    doc.add_paragraph("上表中纵向合并的「口令策略」应只出现一次，不应整列重复。")

    # ---- 图片
    doc.add_picture(str(img), width=Inches(3.0))
    doc.paragraphs[-1].alignment = WD_ALIGN_PARAGRAPH.CENTER

    # ---- 手动格式化的伪标题（没有用 Heading 样式）
    p = doc.add_paragraph()
    run = p.add_run("2. 日志审计")
    run.bold = True
    run.font.size = Pt(18)

    doc.add_paragraph("日志须集中采集并留存不少于 180 天，关键操作须可追溯到人。")

    # 更小的伪标题
    p2 = doc.add_paragraph()
    r2 = p2.add_run("2.1 留存要求")
    r2.bold = True
    r2.font.size = Pt(13.5)

    doc.add_paragraph("审计日志、安全日志、应用日志分别独立存储，避免相互覆盖。")

    # ---- 长段落 + 加粗：不该被误判为标题
    p3 = doc.add_paragraph()
    r3 = p3.add_run(
        "本章节所述全部要求均以等保三级为最低基准，若业务系统涉及重要数据或"
        "关键信息基础设施，应在此基础上按行业监管要求进一步收紧，并在变更评审中"
        "同步更新本规范的对应条目，确保文档与实际配置始终保持一致。"
    )
    r3.bold = True

    # ---- 引用样式
    doc.add_paragraph("以上条款自发布之日起执行。", style="Quote")

    target = out_dir / "安全加固规范.docx"
    doc.save(str(target))
    return target


if __name__ == "__main__":
    import sys
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("./_test/docs")
    p = build(out)
    print(f"已生成: {p}  ({p.stat().st_size} 字节)")
