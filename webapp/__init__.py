# -*- coding: utf-8 -*-
"""
FeatherAgent 网页版

浏览器访问的后端实现。与 Rust 内核共用同一套前端（webapp/static/）
和同一套 RPC 方法名，区别只在于一个需要编译、一个开箱即用。

启动：python -m webapp
"""

__version__ = "1.2.1-web"
