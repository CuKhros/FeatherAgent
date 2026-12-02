#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
用 Word/WPS 的 COM 接口把 .docx 另存成真正的 .doc（97-2003 二进制格式），
用来验证 word_reader 的 .doc 回退链是否真的能走通。

FileFormat 取值：
    0  = wdFormatDocument   (.doc，Word 97-2003)
    16 = wdFormatDocumentDefault (.docx)
"""

import sys
from pathlib import Path

import win32com.client as win32

src = Path(sys.argv[1]).resolve()
dst = Path(sys.argv[2]).resolve()

app = None
try:
    app = win32.Dispatch("Word.Application")
    app.Visible = False
    try:
        app.DisplayAlerts = 0
    except Exception:
        pass

    doc = app.Documents.Open(str(src), ReadOnly=True)
    try:
        doc.SaveAs2(str(dst), FileFormat=0)
    finally:
        doc.Close(False)
    print(f"已生成 .doc: {dst}  ({dst.stat().st_size} 字节)")
finally:
    if app is not None:
        try:
            app.Quit()
        except Exception:
            pass
