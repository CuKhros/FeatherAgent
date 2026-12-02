// 页面交互冒烟测试
// 用 jsdom 真实加载 index.html + app.js，验证点击链路。
// 只看「元素是否存在」不够——之前的 bug 就是元素在、但绑定没执行 / 定位在视口外。

const fs = require("fs");
const path = require("path");
const { JSDOM } = require("jsdom");

const STATIC = "D:/weijiaguang/workbudd/work/2026-12-01-19-54-57/FeatherAgent-main/webapp/static";
const NL = String.fromCharCode(10);

let pass = 0, fail = 0;
function check(name, ok, detail) {
  if (ok) { pass++; console.log("  [ok]   " + name); }
  else { fail++; console.log("  [FAIL] " + name + (detail ? "  <- " + detail : "")); }
}

async function main() {
  const html = fs.readFileSync(path.join(STATIC, "index.html"), "utf8").replace("{{VERSION}}", "1.2.1");
  const js = fs.readFileSync(path.join(STATIC, "app.js"), "utf8");

  const dom = new JSDOM(html, { runScripts: "outside-only", pretendToBeVisual: true, url: "http://127.0.0.1:8800/" });
  const { window } = dom;

  // 假后端
  window.fetch = async (url, opts) => {
    let req = {};
    try { req = JSON.parse(opts && opts.body ? opts.body : "{}"); } catch (e) {}
    const m = req.method || "";
    let result = {};
    if (m === "session.list") result = { sessions: [
      { id: "sess-a", title: "测试对话A", workspace: "default", turns: 2 },
      { id: "sess-b", title: "测试对话B", workspace: "default", turns: 1 },
    ] };
    else if (m === "session.resume") result = { events: [], total: 0, workspace: "default" };
    else if (m === "config.get") result = { kb_enabled: true, context_window: 16384 };
    else if (m === "llm.status") result = { online: true, thinking: true, model_present: true, models: ["kb-analyst"] };
    else if (m === "session.delete") result = { ok: true };
    else if (m === "kb.libs.list") result = { libraries: [{ name: "默认", path: "kb/data/kbdb", enabled: true, exists: true, chunks: 12 }] };
    else if (m === "provider.models") result = { models: [] };
    else if (m === "plugin.list") result = { registry: [], live: [] };
    else if (m === "workspace.list") result = { workspaces: [] };
    else if (m === "ctx.inspect") result = { snapshot: { stats: {} }, state: "idle", turn: 0 };
    return {
      ok: true, status: 200,
      json: async () => ({ jsonrpc: "2.0", id: req.id, result }),
      text: async () => JSON.stringify(result),
    };
  };
  window.EventSource = function () { this.close = function () {}; this.addEventListener = function () {}; };
  // WebSocket 立即失败：初始化链会走 SSE 回退继续跑，
  // 否则 openWs 要等 3 秒握手超时，后面的 refreshSessions / 思考开关检测都来不及
  window.WebSocket = function () {
    const sock = this;
    sock.readyState = 3;
    sock.close = function () {};
    setTimeout(function () { if (sock.onerror) sock.onerror(new window.Event("error")); }, 0);
  };
  window.WebSocket.OPEN = 1;
  window.prompt = function () { return "sess-test"; };

  try {
    window.eval(js);
  } catch (e) {
    console.log("  [FATAL] app.js 顶层执行失败: " + e.message);
    process.exit(1);
  }

  await new Promise(function (r) { setTimeout(r, 400); });

  const $ = function (id) { return window.document.getElementById(id); };
  const probe = function (id) {
    const el = $(id);
    return el ? typeof el.onclick : "missing";
  };

  console.log("== 初始化 ==");
  const initErr = window.__initError || "";
  check("初始化无异常", !initErr, initErr.split(NL)[0]);
  if (initErr) {
    console.log("--- 错误栈 ---");
    initErr.split(NL).slice(0, 8).forEach(function (l) { console.log("  " + l.trim()); });
    console.log("-------------");
  }
  check("btn-send 已绑定", probe("btn-send") === "function", probe("btn-send"));
  check("btn-attach 已绑定", probe("btn-attach") === "function", probe("btn-attach"));
  check("btn-side-toggle 已绑定", probe("btn-side-toggle") === "function", probe("btn-side-toggle"));

  console.log("");
  console.log("== 侧栏两态 ==");
  const side = $("sidebar");
  const mainEl = window.document.querySelector("main");
  check("默认收起", side && side.classList.contains("collapsed"));
  check("main 带 rail 类", mainEl && mainEl.classList.contains("rail"));

  console.log("");
  console.log("== 点击加号 ==");
  const plus = $("plus-menu");
  const kbPop = $("kb-pop");
  $("btn-attach").dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
  check("菜单显示", plus && !plus.classList.contains("hidden"), plus ? plus.className : "no element");

  console.log("");
  console.log("== 点击菜单「知识库」 ==");
  const kbItem = plus.querySelector('.pm-item[data-act="kb"]');
  check("菜单含知识库项", !!kbItem);
  if (kbItem) {
    kbItem.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
    await new Promise(function (r) { setTimeout(r, 400); });
    check("菜单已收起", plus.classList.contains("hidden"));
    check("弹层已展开", !kbPop.classList.contains("hidden"), kbPop.className);
    const master = $("kb-master");
    check("总开关已回填", master && master.checked === true);
    const rows = $("kb-pop-libs") ? $("kb-pop-libs").querySelectorAll(".kb-lib-row") : [];
    check("分库列表已渲染", rows.length > 0, "rows=" + rows.length);
  }

  console.log("");
  console.log("== 弹层定位 ==");
  let el = kbPop, inMain = false;
  while (el) { if (el.tagName === "MAIN") { inMain = true; break; } el = el.parentElement; }
  check("在 main 内", inMain);
  check("与输入框同容器", kbPop.parentElement.className.indexOf("composer") !== -1, kbPop.parentElement.className);

  console.log("");
  console.log("== 思考模式开关 ==");
  const thinkBtn = $("btn-think");
  check("btn-think 元素存在", !!thinkBtn);
  check("btn-think 已绑定", probe("btn-think") === "function", probe("btn-think"));
  // mock llm.status 返回 thinking:true，等待异步检测完成后按钮应可见
  await new Promise(function (r) { setTimeout(r, 300); });
  check("思考模型时按钮可见", thinkBtn && !thinkBtn.classList.contains("hidden"),
        thinkBtn ? thinkBtn.className : "missing");
  if (thinkBtn) {
    thinkBtn.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
    check("点击后进入开启态", thinkBtn.classList.contains("active"));
    thinkBtn.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
    check("再点恢复关闭态", !thinkBtn.classList.contains("active"));
  }

  console.log("");
  console.log("== 历史对话删除 ==");
  const sessItems = window.document.querySelectorAll("#session-list .sess-item");
  check("会话列表已渲染", sessItems.length >= 2, "count=" + sessItems.length);
  const delBtns = window.document.querySelectorAll("#session-list .sess-del");
  check("每行有删除按钮", delBtns.length === sessItems.length && delBtns.length > 0,
        "del=" + delBtns.length + " items=" + sessItems.length);
  // 点击删除：confirm 弹窗自动确认
  let confirmMsg = "";
  window.confirm = function (msg) { confirmMsg = msg; return true; };
  if (delBtns.length) {
    delBtns[0].dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
    await new Promise(function (r) { setTimeout(r, 300); });
    check("删除触发确认框", confirmMsg.indexOf("删除对话") !== -1, confirmMsg.slice(0, 30));
  }

  console.log("");
  console.log("====================================================");
  console.log("  通过 " + pass + " / " + (pass + fail));
  console.log("====================================================");
  process.exit(fail ? 1 : 0);
}

main().catch(function (e) { console.error("测试脚本异常:", e); process.exit(1); });
