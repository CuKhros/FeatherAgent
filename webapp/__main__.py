#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
FeatherAgent 网页版 · 启动入口

    python -m webapp                     默认 127.0.0.1:8800
    python -m webapp --port 9000
    python -m webapp --host 0.0.0.0      允许局域网访问
    python -m webapp --no-browser        不自动开浏览器

启动前会检查 Ollama 是否在线，不在线只警告不阻止——网页版仍能浏览
历史会话和配置，只是发消息会失败。一上来就退出会让用户以为程序坏了。
"""

from __future__ import annotations

import argparse
import sys
import threading
import webbrowser

from . import config as cfgmod
from .llm import Ollama
from .server import STATIC, serve


def _check_env() -> None:
    if not (STATIC / "index.html").exists():
        print(f"[错误] 找不到前端文件: {STATIC / 'index.html'}")
        raise SystemExit(1)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="webapp", description="FeatherAgent 网页版")
    ap.add_argument("--host", default="127.0.0.1",
                    help="监听地址，默认仅本机；局域网演示用 0.0.0.0")
    ap.add_argument("--port", type=int, default=8800)
    ap.add_argument("--no-browser", action="store_true", help="不自动打开浏览器")
    ap.add_argument("--dev", action="store_true",
                    help="开发模式：前端文件改动后浏览器自动刷新")
    args = ap.parse_args(argv)

    _check_env()

    cfg = cfgmod.load()
    cli = Ollama(cfg["base_url"])
    online = cli.alive()

    print("=" * 62)
    print("  FeatherAgent · 网页版")
    print("=" * 62)
    print(f"  配置     : {cfgmod.CONFIG_PATH}")
    print(f"  模型服务 : {cfg['base_url']}  "
          f"{'[在线]' if online else '[离线]'}")
    if online:
        models = cli.models()
        print(f"  可用模型 : {', '.join(models) if models else '（无）'}")
        # Ollama 的模型名带 :tag 后缀，配置里通常只写模型名。
        # 直接比对会误报「不在列表中」，所以只比冒号前的部分。
        base = {m.split(":")[0] for m in models}
        if models and cfg["model"].split(":")[0] not in base:
            print(f"  [提示] 配置里的模型 {cfg['model']!r} 不在列表中，"
                  f"可在设置页改选")
    else:
        print("  [警告] Ollama 未响应。可以浏览界面和历史，但发消息会失败。")
        print("         先启动 Ollama（桌面快捷方式），再刷新页面。")
    print(f"  前端目录 : {STATIC}")
    if args.dev:
        print("  开发模式 : 已开启（改前端文件自动刷新）")
    print("-" * 62)
    print(f"  访问地址 : http://{'127.0.0.1' if args.host in ('0.0.0.0', '') else args.host}:{args.port}")
    print("  停止     : Ctrl+C")
    print("=" * 62)

    srv = serve(args.host, args.port)

    if args.dev:
        from pathlib import Path as _P
        from .watcher import DevWatcher
        DevWatcher(_P(__file__).resolve().parent.parent).start()

    if not args.no_browser:
        url = f"http://127.0.0.1:{args.port}"
        threading.Timer(1.0, lambda: webbrowser.open(url)).start()

    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print("\n已停止")
    finally:
        srv.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
