#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""诊断：.doc 经 COM 转成 docx 之后，图片到底还在不在包里。

分两层看：
  1. docx 压缩包里有没有 word/media/*  —— 说明转换本身有没有丢图
  2. 有的话，再看 XML 里的 a:blip 引用   —— 说明解析器有没有漏读
"""

import sys
import tempfile
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from word_reader import _doc_to_docx, _paragraph_images  # noqa: E402

src = Path(sys.argv[1]).resolve()
workdir = Path(tempfile.mkdtemp(prefix="diag_"))

conv, backend, err = _doc_to_docx(src, workdir)
print(f"转换后端 : {backend}")
print(f"产物     : {conv}")
if err:
    print(f"错误     : {err}")
    sys.exit(1)

z = zipfile.ZipFile(conv)
media = [n for n in z.namelist() if "/media/" in n]
print(f"包内媒体 : {len(media)} 个 {media}")

doc_xml = z.read("word/document.xml").decode("utf-8", "replace")
print(f"document.xml 中 blip 引用数: {doc_xml.count('a:blip')}")
print(f"document.xml 中 drawing 数: {doc_xml.count('<w:drawing')}")
print(f"document.xml 中 pict 数   : {doc_xml.count('<w:pict')}")
print(f"document.xml 中 object 数 : {doc_xml.count('<w:object')}")

from docx import Document  # noqa: E402

d = Document(str(conv))
print(f"python-docx 读到 inline_shapes: {len(d.inline_shapes)}")
n = sum(len(_paragraph_images(p)) for p in d.paragraphs)
print(f"_paragraph_images 累计 rId   : {n}")
