// FeatherAgent WebUI：默认 WebSocket（同连接 RPC + 事件推送），失败回退 HTTP + SSE。
// token 从 URL fragment 读取后立刻从地址栏抹掉（不进 Referer、不进历史标题）。

(() => {
  const $ = (s) => document.querySelector(s);
  const PROVIDER_DEFAULT_BASE = {
    "provider-ollama": "http://127.0.0.1:11434",
    "provider-llamacpp": "http://127.0.0.1:8080",
    "provider-ninfer": "http://127.0.0.1:8080",
    "provider-lmstudio": "http://127.0.0.1:1234",
    "provider-vllm": "http://127.0.0.1:8000",
    "provider-openai": "http://127.0.0.1:8080",
  };
  const DEFAULT_BASE_SET = new Set(Object.values(PROVIDER_DEFAULT_BASE));

  let token = "";
  {
    const m = location.hash.match(/token=([0-9a-fA-F]+)/);
    if (m) token = m[1];
    if (token) history.replaceState(null, "", location.pathname + location.search);
  }
  // 不再弹 prompt 强制要 token。网页版后端不校验 token，空串完全可用；
  // 之前在这里弹窗且取消后 return，初始化链直接中断——侧栏停在展开态、
  // 布局错乱、所有按钮无响应，用户看到的「右下角文字/按钮被截断」就是这个
  // 半初始化状态的表现。内核模式（需要 token）会在首个 RPC 收到 401，
  // 界面提示 token 无效，那时再引导用户在 URL 后面加 #token=xxx 刷新。

  let rpcId = 1;
  let current = null;
  let sessions = [];
  let pendingConfirm = null;
  let attachments = [];
  let attaching = false;
  let ws = null;
  let cfg = null;
  let providers = [];
  let cfgModels = [];
  let pluginData = { registry: [], live: [] };
  let pluginDetailName = "";
  // 当前打开的插件设置声明：{name, root, fields, values}，由内核 plugin.settings 转述。
  let pluginSettings = null;
  let workspaces = [];
  let curState = "idle";
  const pending = new Map();
  // 思考模式：仅当当前模型支持深度思考时按钮才可见；thinkOn 跟随按钮
  let thinkOn = false;
  let modelSupportsThinking = false;
  // 流式渲染：第一条 chunk 到达时创建消息框，之后增量追加
  let streamEl = null, streamText = "", streamThink = "";

  function esc(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  async function httpRpc(method, params = {}) {
    const res = await fetch("/rpc", {
      method: "POST",
      headers: { "Content-Type": "application/json", "Authorization": "Bearer " + token },
      body: JSON.stringify({ jsonrpc: "2.0", id: rpcId++, method, params }),
    });
    if (res.status === 401) throw new Error("token 无效");
    const j = await res.json();
    if (j.error) throw new Error(j.error.message || "RPC 错误");
    return j.result;
  }

  function wsRpc(method, params = {}, timeoutMs = 30000) {
    return new Promise((resolve, reject) => {
      const id = rpcId++;
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`RPC 超时：${method}`));
      }, timeoutMs);
      pending.set(id, { resolve, reject, timer });
      try {
        ws.send(JSON.stringify({ jsonrpc: "2.0", id, method, params }));
      } catch (e) {
        clearTimeout(timer);
        pending.delete(id);
        reject(e);
      }
    });
  }

  async function rpc(method, params = {}, timeoutMs = 30000) {
    if (ws && ws.readyState === WebSocket.OPEN) return wsRpc(method, params, timeoutMs);
    return httpRpc(method, params);
  }

  function setState(state) {
    curState = state || "idle";
    $("#state-label").textContent = state;
    const dot = $("#state-dot");
    dot.className = "dot " + (state === "running" || state === "generating" ? "running" : state === "cancelled" ? "cancelled" : "idle");
    $("#session-label").textContent = current ? "会话 " + current : "未选择会话";
    renderSendBtn();
  }

  // 发送 / 停止二态按钮：生成中变 ■，点击 = 紧急停止（chat.stop）
  function isRunning() {
    return ["running", "assembling", "generating", "tool_executing"].includes(curState);
  }
  function renderSendBtn() {
    const b = $("#btn-send");
    if (!b) return;
    const running = isRunning();
    b.textContent = running ? "■" : "↑";
    b.title = running ? "停止生成" : "发送";
    b.classList.toggle("stop", running);
  }

  function mdInline(src) {
    let t = esc(src);
    t = t.replace(/`([^`]+)`/g, '<code class="inline">$1</code>');
    t = t.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    t = t.replace(/\*([^*]+)\*/g, "<em>$1</em>");
    t = t.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (m, label, url) => {
      if (!/^https?:\/\//i.test(url)) return m;
      return `<a href="${url}" target="_blank" rel="noopener noreferrer">${label}</a>`;
    });
    return t;
  }

  function splitTableRow(line) {
    let s = String(line).trim();
    if (s.startsWith("|")) s = s.slice(1);
    if (s.endsWith("|") && !s.endsWith("\\|")) s = s.slice(0, -1);
    const cells = [];
    let cur = "";
    let code = false;
    for (let i = 0; i < s.length; i++) {
      const ch = s[i];
      if (ch === "\\" && s[i + 1] === "|") { cur += "|"; i++; continue; }
      if (ch === "\x60") { code = !code; cur += ch; continue; }
      if (ch === "|" && !code) { cells.push(cur.trim()); cur = ""; continue; }
      cur += ch;
    }
    cells.push(cur.trim());
    return cells;
  }

  function tableAlign(cell) {
    const c = String(cell).trim();
    if (/^:-+:$/.test(c)) return "center";
    if (/^-+:$/.test(c)) return "right";
    return "left";
  }

  function tableSeparator(line, cols) {
    const cells = splitTableRow(line);
    if (cols < 2 || cells.length !== cols) return null;
    if (!cells.every((c) => /^:?-{3,}:?$/.test(String(c).replace(/\s+/g, "")))) return null;
    return cells;
  }

  function renderTable(header, aligns, rows) {
    const head = header.map((c, i) =>
      `<th${aligns[i] !== "left" ? ` style="text-align:${aligns[i]}"` : ""}>${mdInline(c)}</th>`
    ).join("");
    const body = rows.map((row) => {
      const cells = row.slice();
      while (cells.length < header.length) cells.push("");
      if (cells.length > header.length) {
        cells.splice(header.length - 1, cells.length - header.length + 1,
          cells.slice(header.length - 1).join(" | "));
      }
      return "<tr>" + cells.map((c, i) =>
        `<td${aligns[i] !== "left" ? ` style="text-align:${aligns[i]}"` : ""}>${mdInline(c)}</td>`
      ).join("") + "</tr>";
    }).join("");
    return `<div class="table-wrap"><table><thead><tr>${head}</tr></thead><tbody>${body}</tbody></table></div>`;
  }

  function renderMarkdown(text) {
    const lines = String(text || "").replace(/\r/g, "").split("\n");
    const out = [];
    let para = [];
    let list = null;
    let inCode = false;
    const flushPara = () => {
      if (para.length) {
        out.push("<p>" + para.map(mdInline).join("<br>") + "</p>");
        para = [];
      }
    };
    const closeList = () => {
      if (list) { out.push(`</${list}>`); list = null; }
    };
    const ensureList = (kind) => {
      flushPara();
      if (list !== kind) { closeList(); out.push(`<${kind}>`); list = kind; }
    };
    for (let li = 0; li < lines.length; li++) {
      const raw = lines[li];
      const line = raw.replace(/\s+$/g, "");
      if (/^```/.test(line.trim())) {
        flushPara(); closeList();
        if (!inCode) {
          const lang = line.trim().slice(3).trim();
          out.push(`<pre class="code">${lang ? `<code class="lang-${esc(lang)}">` : "<code>"}`);
          inCode = true;
        } else {
          out.push("</code></pre>");
          inCode = false;
        }
        continue;
      }
      if (inCode) { out.push(esc(raw) + "\n"); continue; }
      if (!line.trim()) { flushPara(); closeList(); continue; }
      if (line.includes("|") && li + 1 < lines.length) {
        const header = splitTableRow(line);
        const sep = tableSeparator(lines[li + 1], header.length);
        if (sep) {
          flushPara(); closeList();
          const aligns = sep.map(tableAlign);
          const rows = [];
          let j = li + 2;
          while (j < lines.length) {
            const rowLine = lines[j].replace(/\s+$/g, "");
            if (!rowLine.trim() || !rowLine.includes("|")) break;
            rows.push(splitTableRow(rowLine));
            j += 1;
          }
          out.push(renderTable(header, aligns, rows));
          li = j - 1;
          continue;
        }
      }
      const h = line.match(/^(#{1,6})\s+(.*)$/);
      if (h) {
        flushPara(); closeList();
        out.push(`<h${h[1].length}>${mdInline(h[2])}</h${h[1].length}>`);
        continue;
      }
      if (/^\s*([-*_])\1\1+\s*$/.test(line)) {
        flushPara(); closeList(); out.push("<hr>"); continue;
      }
      const ul = line.match(/^\s*[-*+]\s+(.*)$/);
      if (ul) { ensureList("ul"); out.push(`<li>${mdInline(ul[1])}</li>`); continue; }
      const ol = line.match(/^\s*\d+[.)]\s+(.*)$/);
      if (ol) { ensureList("ol"); out.push(`<li>${mdInline(ol[1])}</li>`); continue; }
      const quote = line.match(/^\s*>\s?(.*)$/);
      if (quote) {
        flushPara(); closeList();
        out.push(`<blockquote>${mdInline(quote[1])}</blockquote>`);
        continue;
      }
      para.push(line);
    }
    flushPara(); closeList();
    if (inCode) out.push("</code></pre>");
    return out.length ? out.join("") : esc(text);
  }

  // ---------------- 等待气泡 ----------------

  function showTyping(label) {
    hideTyping();
    const box = $("#messages");
    if (!box) return;
    const el = document.createElement("div");
    el.id = "typing-indicator";
    el.className = "msg assistant typing";
    el.innerHTML =
      '<span class="role">assistant</span>' +
      '<div class="typing-body">' +
        '<span class="typing-dots"><i></i><i></i><i></i></span>' +
        '<span class="typing-label">' + esc(label || "正在思考…") + '</span>' +
      '</div>';
    box.appendChild(el);
    box.scrollTop = box.scrollHeight;
  }

  function hideTyping() {
    const el = $("#typing-indicator");
    if (el) el.remove();
  }

  // ---------------- 流式输出 ----------------
  // 后端逐字推 model.chunk；第一条到达时把等待气泡换成正式消息框，
  // 之后增量渲染。思考内容单独一块，回答开始后折叠成摘要可点开。
  // 完整文本落库后后端仍会推一条 model.message 定稿——如果流式框还在，
  // 就地替换而不是再插一条，避免回答重复。

  function beginStream() {
    hideTyping();
    const box = $("#messages");
    const div = document.createElement("div");
    div.id = "streaming-msg";
    div.className = "msg assistant md streaming";
    div.innerHTML =
      '<span class="role">assistant</span>' +
      '<div class="stream-think hidden">' +
        '<div class="stream-think-head">' +
          '<span class="stream-think-label">思考中</span>' +
          '<span class="typing-dots"><i></i><i></i><i></i></span>' +
        '</div>' +
        '<div class="stream-think-text"></div>' +
      '</div>' +
      '<div class="md-body"></div>';
    box.appendChild(div);
    box.scrollTop = box.scrollHeight;
    streamEl = div;
    streamText = "";
    streamThink = "";
  }

  function appendStreamThink(t) {
    // 第二道闸：开关没开时丢弃 thinking——后端已经拦过一次，
    // 这里防的是「开关被换模型重置但本轮还挂着旧状态」之类的时序漏洞
    if (!thinkOn) return;
    if (!streamEl) beginStream();
    const think = streamEl.querySelector(".stream-think");
    if (!think) return;
    think.classList.remove("hidden");
    streamThink += t;
    const tx = streamEl.querySelector(".stream-think-text");
    if (tx) tx.textContent = streamThink;
    $("#messages").scrollTop = $("#messages").scrollHeight;
  }

  function appendStream(delta) {
    if (!streamEl) beginStream();
    // 正文开始：思考区折叠成摘要，点击可展开查看完整推理
    const think = streamEl.querySelector(".stream-think");
    if (think && !think.classList.contains("collapsed") && streamThink) {
      think.classList.add("collapsed");
      const label = streamEl.querySelector(".stream-think-label");
      if (label) label.textContent = "已深度思考（点击查看）";
      const dots = streamEl.querySelector(".typing-dots");
      if (dots) dots.remove();
      think.querySelector(".stream-think-text").textContent = streamThink;
      think.querySelector(".stream-think-head").onclick = () =>
        think.classList.toggle("collapsed");
    }
    streamText += delta;
    const body = streamEl.querySelector(".md-body");
    if (body) body.innerHTML = renderMarkdown(streamText);
    $("#messages").scrollTop = $("#messages").scrollHeight;
  }

  function finalizeStream(finalText) {
    if (!streamEl) return;
    const text = (finalText || streamText).trim();
    const div = document.createElement("div");
    div.className = "msg assistant md";
    div.innerHTML = '<span class="role">assistant</span>' + renderMarkdown(text);
    // 保留思考块（如果有），插在正文前面
    const think = streamEl.querySelector(".stream-think");
    if (think && streamThink) {
      think.classList.add("collapsed");
      const label = think.querySelector(".stream-think-label");
      if (label) label.textContent = "已深度思考（点击查看）";
      const dots = think.querySelector(".typing-dots");
      if (dots) dots.remove();
      div.appendChild(think);
      think.querySelector(".stream-think-head").onclick = () =>
        think.classList.toggle("collapsed");
      const body = document.createElement("div");
      body.className = "md-body";
      body.innerHTML = renderMarkdown(text);
      div.appendChild(body);
    }
    streamEl.replaceWith(div);
    streamEl = null; streamText = ""; streamThink = "";
    $("#messages").scrollTop = $("#messages").scrollHeight;
  }

  // ---------------- 思考模式开关 ----------------

  async function refreshThinkToggle() {
    modelSupportsThinking = false;
    const btn = $("#btn-think");
    if (!btn) return;
    try {
      const d = await rpc("llm.status", {}, 20000);
      modelSupportsThinking = !!d.thinking;
    } catch {
      modelSupportsThinking = false;
    }
    // 模型不支持时连开关一起藏起来，并重置状态——
    // 否则换模型后残留的 thinkOn 会让后端对不支持思考的模型硬发 think 参数
    btn.classList.toggle("hidden", !modelSupportsThinking);
    if (!modelSupportsThinking) {
      thinkOn = false;
      btn.classList.remove("active");
    }
    btn.title = modelSupportsThinking
      ? (thinkOn ? "深度思考：已开启" : "深度思考：关闭（点击开启）")
      : "深度思考";
  }

  // ---------------- 历史对话删除 ----------------

  async function deleteSession(id, ev) {
    if (ev) ev.stopPropagation();   // 别触发整行的 resume
    const s = sessions.find((x) => x.id === id);
    const label = (s && (s.title || s.id)) || id;
    if (!confirm('删除对话「' + label + '」？\n删除后无法恢复。')) return;
    try {
      await rpc("session.delete", { session: id });
      if (id === current) {
        // 删的是正在看的会话：清空界面并自动开一个新会话
        current = null;
        $("#messages").innerHTML = "";
        await createSession();
      }
      await refreshSessions();
      $("#hint").textContent = "已删除对话";
    } catch (e) {
      $("#hint").textContent = "删除失败：" + e.message;
    }
  }

  function addMessage(role, text) {
    if (!text) return;
    const markdown = role === "assistant";
    const div = document.createElement("div");
    div.className = "msg " + role + (markdown ? " md" : "");
    div.innerHTML = `<span class="role">${esc(role)}</span>${markdown ? renderMarkdown(text) : esc(text)}`;
    $("#messages").appendChild(div);
    $("#messages").scrollTop = $("#messages").scrollHeight;
  }

  function renderSessions() {
    const box = $("#session-list");
    box.innerHTML = "";
    if (!sessions.length) {
      box.innerHTML = '<div class="sess-item"><div class="sess-title" style="opacity:.5">还没有对话</div></div>';
      return;
    }
    for (const s of sessions) {
      const div = document.createElement("div");
      div.className = "sess-item" + (s.id === current ? " active" : "");
      // 标题取第一条用户消息，显示不出 id；id 放 title 属性里便于排查
      div.title = s.id + " · " + (s.workspace || "default");
      div.innerHTML =
        '<div class="sess-title">' + esc(s.title || s.id) + '</div>' +
        '<div class="sess-sub">' + esc(s.workspace || "default") +
        ' · ' + (s.turns || 0) + ' 轮</div>';
      div.onclick = () => resume(s.id);
      // 删除按钮：hover 行时出现；stopPropagation 防止触发恢复
      const del = document.createElement("button");
      del.className = "sess-del";
      del.title = "删除对话";
      del.textContent = "×";
      del.onclick = (ev) => deleteSession(s.id, ev);
      div.appendChild(del);
      box.appendChild(div);
    }
  }

  async function refreshSessions() {
    try {
      const v = await rpc("session.list");
      sessions = v.sessions || [];
      renderSessions();
    } catch (e) {
      $("#conn").textContent = "内核不可用：" + e.message;
    }
  }

  // ---- 右下角运行状态：上下文用量 + 生成速度 ----
  // 后端 chat.finished 不带 usage，所以速度按「输出字符数 / 端到端耗时」估算。
  // 中文场景下 1 字符约等于 1 token，这个估算和真实值差距在 10% 以内。
  let turnStart = 0, turnChars = 0;

  function updateMeter(total, world, pct) {
    const c = $("#meterCtx");
    if (c) c.textContent = total + " / " + world;
    const b = $("#meterBar");
    if (b) b.style.width = pct + "%";
    const m = $("#meter");
    if (m) m.title = "上下文 " + total + " / " + world + " tokens（" + pct + "%）";
  }

  function finishTurn() {
    const el = $("#meterSpeed");
    if (!el) return;
    if (!turnStart || !turnChars) { el.textContent = "—"; return; }
    const sec = Math.max((Date.now() - turnStart) / 1000, 0.001);
    el.textContent = (turnChars / sec).toFixed(1) + " tok/s";
    turnStart = 0; turnChars = 0;
  }

  async function refreshCtx() {
    if (!current) return;
    try {
      const v = await rpc("ctx.inspect", { session: current });
      const snap = v.snapshot || {};
      const st = snap.stats || {};
      const world = (cfg && cfg.context_window) || 16384;
      const total = st.total_tokens || 0;
      const pct = Math.min(100, Math.round((total / world) * 100));
      const layers = st.layers || {};
      const rows = [
        `<span class="k">预算</span> ${total} / ${world} tokens (${pct}%)<div class="bar"><i style="width:${pct}%"></i></div>`,
        `<span class="k">L1</span> ${layers.l1_window_messages || 0} 条 · <span class="k">L2</span> ${layers.l2_summary_cards || 0} 卡 · <span class="k">L3</span> ${layers.l3_task_state_tokens || 0} tok · <span class="k">L4</span> ${layers.l4_recalled_items || 0} 项`,
        `<span class="k">system</span> ${st.system_tokens || 0} · <span class="k">tools</span> ${st.tools_tokens || 0} · <span class="k">skills</span> ${st.skills_tokens || 0}`,
        `<span class="k">history</span> ${st.history_tokens || 0} · <span class="k">summary</span> ${st.summary_tokens || 0} · <span class="k">recall</span> ${st.recall_tokens || 0}`,
        `<span class="k">模型</span> ${esc(snap.model || "-")} · <span class="k">事件</span> ${snap.turns || 0} · <span class="k">回合</span> ${v.turn || 0}`,
      ];
      const goal = snap.task_state && snap.task_state.goal;
      if (goal) rows.push(`<span class="k">目标</span> ${esc(goal)}`);
      const ctxEl = $("#ctx");
      // 右侧上下文面板已移除，快照只用于底部状态条
      if (ctxEl) ctxEl.innerHTML = rows.join("<br>");
      updateMeter(total, world, pct);
      setState(v.state || "idle");
    } catch (e) {
      const ctxEl2 = $("#ctx");
      if (ctxEl2) ctxEl2.textContent = "读取快照失败：" + e.message;
    }
  }

  function replayEvents(events) {
    for (const e of events || []) {
      const p = e.payload || {};
      if (e.kind === "user.message") {
        if (p.source === "steer") addMessage("user steer", "引导：" + (p.text || ""));
        else addMessage("user", p.text || "");
      } else if (e.kind === "model.message" && p.text) {
        addMessage("assistant", p.text);
      } else if (e.kind === "tool.result") {
        const r = p.result || {};
        addMessage("tool", `${p.name || "tool"} → ${r.status || "ok"}${r.content ? "\n" + String(r.content).slice(0, 1200) : ""}`);
      } else if (e.kind === "tool.error") {
        addMessage("system", `工具失败：${p.error || p.name || ""}`);
      } else if (e.kind === "context.compacted" && p.summary) {
        addMessage("system", "上下文已压缩：" + p.summary);
      }
    }
  }

  async function resume(id) {
    try {
      const v = await rpc("session.resume", { session: id });
      current = id;
      attachments = [];
      renderAttachments();
      $("#messages").innerHTML = "";
      const ws = (v && v.workspace) || "default";
      addMessage("system", `已恢复会话 ${id}｜项目 ${ws}｜共 ${v.total || 0} 条事件`);
      replayEvents(v.events);
      if ([...$("#new-workspace").options].some((o) => o.value === ws)) $("#new-workspace").value = ws;
      $("#hint").textContent = "";
      renderSessions();
      await refreshCtx();
    } catch (e) {
      $("#hint").textContent = "恢复失败：" + e.message;
    }
  }

  async function refreshWorkspaces() {
    try {
      const v = await rpc("workspace.list");
      workspaces = v.workspaces || [];
      const sel = $("#new-workspace");
      const old = sel.value;
      sel.innerHTML = "";
      for (const w of workspaces) {
        const o = document.createElement("option");
        o.value = w.name;
        o.textContent = `${w.name}${w.has_agent ? " · 项目" : ""}`;
        sel.appendChild(o);
      }
      if (old && workspaces.some((w) => w.name === old)) sel.value = old;
      else if (workspaces.some((w) => w.name === "default")) sel.value = "default";
      if (!workspaces.length) {
        const o = document.createElement("option");
        o.value = "default";
        o.textContent = "default";
        sel.appendChild(o);
      }
    } catch (e) {
      $("#hint").textContent = "读取项目工作区失败：" + e.message;
    }
  }

  async function createWorkspace() {
    const name = (prompt("新建项目工作区名（将创建在 workspace_root 下一层）", "") || "").trim();
    if (!name) return;
    try {
      await rpc("workspace.create", { name });
      await refreshWorkspaces();
      $("#new-workspace").value = name;
      $("#hint").textContent = `已创建项目工作区 ${name}，含独立 .featheagent/`;
    } catch (e) {
      $("#hint").textContent = "创建项目失败：" + e.message;
    }
  }

  async function createSession() {
    const id = ($("#new-id").value || "").trim() || "s-webui-" + Date.now().toString(36);
    const workspace = ($("#new-workspace").value || "default").trim();
    try {
      await rpc("session.create", { id, workspace });
      $("#new-id").value = "";
      await refreshSessions();
      await resume(id);
      addMessage("system", "新会话 " + id);
    } catch (e) {
      $("#hint").textContent = "创建失败：" + e.message;
    }
  }


  function renderAttachments() {
    const box = $("#attachments");
    box.innerHTML = "";
    for (const [i, a] of attachments.entries()) {
      const chip = document.createElement("span");
      chip.className = "attachment";
      chip.title = a.path || "";
      const name = document.createElement("span");
      name.textContent = `${a.name || "附件"} (${a.bytes || 0} B)`;
      const path = document.createElement("span");
      path.className = "apath";
      path.textContent = a.path || "";
      const del = document.createElement("button");
      del.type = "button";
      del.textContent = "×";
      del.onclick = () => { attachments.splice(i, 1); renderAttachments(); };
      chip.append(name, path, del);
      box.appendChild(chip);
    }
  }

  function readFileBase64(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onerror = () => reject(new Error("读取文件失败"));
      reader.onload = () => {
        const s = String(reader.result || "");
        const comma = s.indexOf(",");
        if (comma < 0) reject(new Error("文件编码失败"));
        else resolve(s.slice(comma + 1));
      };
      reader.readAsDataURL(file);
    });
  }

  async function attachFiles(files) {
    if (!files || !files.length || attaching) return;
    if (attachments.length + files.length > 8) {
      $("#hint").textContent = "一次最多 8 个附件";
      return;
    }
    attaching = true;
    const btn = $("#btn-attach");
    if (btn) btn.disabled = true;
    let added = 0;
    for (const file of files) {
      if (file.size > 8 * 1024 * 1024) {
        $("#hint").textContent = `文件 ${file.name} 超过 8 MiB，未上传`;
        continue;
      }
      try {
        const data = await readFileBase64(file);
        const v = await httpRpc("file.attach", { name: file.name, data_base64: data }, 60000);
        attachments.push({ name: file.name, path: v.path, bytes: v.bytes || file.size });
        added += 1;
      } catch (e) {
        $("#hint").textContent = `上传 ${file.name} 失败：${e.message}`;
      }
    }
    attaching = false;
    if (btn) btn.disabled = false;
    renderAttachments();
    if (added) $("#hint").textContent = `已添加 ${added} 个附件；发送时会带上工作区路径`;
  }

  function outgoingText(text) {
    let out = text || "";
    for (const a of attachments) {
      if (!out) out = "请查看附件。";
      out += `\n\n[附件] ${a.path}`;
    }
    return out;
  }

  async function send() {
    if (!current) {
      $("#hint").textContent = "先新建或选择会话";
      return;
    }
    const box = $("#input");
    const text = box.value.trim();
    if (!text && !attachments.length) return;
    if (attaching) {
      $("#hint").textContent = "附件上传中，稍等再发送";
      return;
    }
    const outgoing = outgoingText(text);
    const sentAttachments = attachments.slice();
    box.value = "";
    attachments = [];
    renderAttachments();
    turnStart = Date.now(); turnChars = 0;
    const running = ["running", "assembling", "generating", "tool_executing"].includes(curState);
    addMessage(running ? "user steer" : "user", running ? "引导：" + outgoing : outgoing);
    try {
      if (running) {
        await rpc("chat.inject", { session: current, text: outgoing });
        $("#hint").textContent = "引导已插入上下文；当前生成会在边界中断后继续";
      } else {
        await rpc("chat.send", { session: current, text: outgoing, think: thinkOn });
        showTyping("正在思考…");
        setState("running");
        $("#hint").textContent = "";
      }
    } catch (e) {
      attachments = sentAttachments;
      renderAttachments();
      addMessage("system", "发送失败：" + e.message);
      hideTyping();
      $("#hint").textContent = e.message;
    }
  }

  async function cancel() {
    if (!current) return;
    try {
      await rpc("chat.stop", { session: current });
      $("#hint").textContent = "已紧急停止；已生成内容与上下文保留在会话日志";
    } catch (e) {
      $("#hint").textContent = "取消失败：" + e.message;
    }
  }

  async function compact() {
    if (!current) return;
    $("#hint").textContent = "正在生成上下文摘要…";
    try {
      const v = await rpc("context.compact", { session: current }, 200000);
      addMessage("system", `已压缩上下文：${v.compacted_events} 个旧事件 → ${v.summary_chars} 字符摘要`);
      $("#hint").textContent = "压缩完成；旧原文仍保留在会话日志";
      await refreshCtx();
    } catch (e) {
      $("#hint").textContent = "压缩失败：" + e.message;
    }
  }

  async function fork() {
    if (!current) return;
    const target = (prompt("fork 为（空则自动）", current + "-fork") || "").trim();
    try {
      const v = await rpc("session.fork", { session: current, as: target || current + "-fork" });
      addMessage("system", `已 fork，复制 ${v.copied} 条事件`);
      await refreshSessions();
    } catch (e) {
      $("#hint").textContent = "fork 失败：" + e.message;
    }
  }

  function showConfirm(params) {
    pendingConfirm = params.token;
    $("#modal-tool").textContent = `${params.tool}（风险：${params.risk}）`;
    // 光有工具名没法判断：把内核送来的完整命令/参数摊开（rc.3 复测 I5）。
    let preview = params.preview;
    if (!preview && params.arguments !== undefined) {
      try { preview = JSON.stringify(params.arguments, null, 2); } catch { preview = String(params.arguments); }
    }
    $("#modal-preview").textContent = preview || "（内核未提供参数）";
    $("#modal").classList.remove("hidden");
  }

  async function answerConfirm(allow) {
    const token2 = pendingConfirm;
    pendingConfirm = null;
    $("#modal").classList.add("hidden");
    if (!token2) return;
    try {
      await rpc(allow ? "tool.confirm" : "tool.deny", { token: token2, allow });
      addMessage("system", allow ? "已允许危险工具" : "已拒绝危险工具");
    } catch (e) {
      addMessage("system", "确认失败：" + e.message);
    }
  }

  function handleNotification(v) {
    if (v.method === "tool.confirm_request") { showConfirm(v.params || {}); return; }
    if (v.method !== "event") return;
    const k = v.params && v.params.kind;
    const p = (v.params && v.params.payload) || {};
    if (p.session && p.session !== current && p.session !== "_system") return;
    switch (k) {
      case "model.chunk":
        // 流式增量：thinking 是推理内容，delta 是正式回答
        if (p.thinking) appendStreamThink(p.thinking);
        if (p.delta) appendStream(p.delta);
        break;
      case "kb.build.started":
      case "kb.build.log":
        if (window.__kbBuildLog) window.__kbBuildLog(p.line || ("索引任务 " + (p.build || "")));
        break;
      case "kb.build.done":
        if (window.__kbBuildLog) window.__kbBuildLog(
          p.error ? ("[错误] " + p.error) : (p.ok ? "✔ 索引完成" : ("✘ 异常结束（退出码 " + p.code + "）")),
          true, !!p.ok);
        break;
      case "model.message":
        hideTyping();
        if (p.text) {
          turnChars += p.text.length;
          // 流式期间已渲染过的消息就地定稿，不重复插入
          if (streamEl) finalizeStream(p.text);
          else addMessage("assistant", p.text);
        }
        break;
      case "user.message":
        if (p.source === "steer") addMessage("user steer", "引导：" + (p.text || ""));
        break;
      case "context.compacted": {
        const n = p.compacted_events || 0;
        addMessage("system", `上下文已压缩：${n} 个旧事件 → ${p.after_chars || 0} 字符摘要（原文仍在日志）`);
        refreshCtx();
        break;
      }
      case "tool.requested": addMessage("tool", `请求 ${p.tool || "?"}`); break;
      case "tool.result": {
        let brief = "";
        try { brief = JSON.stringify(p.result); } catch { brief = String(p.result); }
        addMessage("tool", `${p.name || "?"} → ${brief.slice(0, 400)}`);
        break;
      }
      case "tool.error": hideTyping(); addMessage("tool", `${p.name || "?"} 业务错误: ${p.error || ""}`); break;
      case "tool.failed": hideTyping(); addMessage("tool", `${p.name || "?"} 插件失败: ${p.error || ""}`); break;
      case "tool.degraded": addMessage("system", `工具熔断：${p.name || "?"}（连续 ${p.failures || 3} 次技术失败）`); break;
      case "review.guide": addMessage("system", `三段校验：已生成 ${p.count || 0} 条验收项`); break;
      case "review.verdict":
        addMessage("system", p.pass
          ? `三段校验第 ${p.round || 1} 轮：通过`
          : `三段校验第 ${p.round || 1} 轮：未通过（${(p.failed || []).join(", ")}）`);
        break;
      case "review.finished":
        if (p.status === "degraded") addMessage("system", `三段校验降级：${p.reason || "无法完成"}，已返回最后一版`);
        else if (p.status === "unapproved") addMessage("system", "三段校验未批准：已达修订上限，返回最后一版（unapproved）");
        break;
      case "config.changed": addMessage("system", "内核配置已更新"); break;
      case "permission.denied": addMessage("system", "拒绝：" + (p.reason || "")); break;
      case "plugin.degraded": addMessage("system", "插件降级（连续失败 3 次）"); break;
      case "subscriber.lagged": addMessage("system", "订阅落后，已丢弃旧事件"); break;
      case "memory.recalled": if ((p.items || []).length) addMessage("system", `召回 ${p.items.length} 条记忆`); break;
      case "chat.finished":
        hideTyping();
        // 兜底：中止或出错时流式框可能没等到定稿事件，就地收尾
        if (streamEl) finalizeStream(streamText);
        addMessage("system", `— 本轮结束（${p.status || "done"}）`);
        setState((p.status === "cancelled" || p.status === "stopped") ? "cancelled" : "idle");
        refreshCtx();
        finishTurn();
        refreshSessions();
        break;
        case "dev.reload":
          console.log("[dev] 前端文件变更，刷新页面");
          location.reload();
          break;
        case "dev.notice":
          $("#hint").textContent = (p.payload && p.payload.text) || "";
          break;
      default: break;
    }
  }

  function setSettingsStatus(text, kind) {
    const el = $("#settings-status");
    el.textContent = text || "";
    el.style.color = kind === "err" ? "var(--danger)" : kind === "ok" ? "var(--accent)" : "var(--muted)";
  }

  function syncTemperature() {
    const n = Number($("#cfg-temperature").value || 0);
    $("#cfg-temperature-val").textContent = n.toFixed(2);
  }

  function syncModelSelect() {
    const sel = $("#cfg-model-select");
    if (!sel) return;
    const current = ($("#cfg-model").value || "").trim();
    sel.value = cfgModels.includes(current) ? current : "";
  }

  function renderModelList() {
    const sel = $("#cfg-model-select");
    if (!sel) return;
    sel.innerHTML = "";
    const ph = document.createElement("option");
    ph.value = "";
    ph.textContent = cfgModels.length
      ? `选择已发现模型（${cfgModels.length}）`
      : "未发现模型（可手填）";
    sel.appendChild(ph);
    // 原生 datalist 会按当前输入值过滤，导致只显示一项；这里用真正的 select 列全量。
    for (const m of cfgModels) {
      const o = document.createElement("option");
      o.value = m;
      o.textContent = m;
      sel.appendChild(o);
    }
    syncModelSelect();
  }

  async function loadProviders() {
    const v = await rpc("plugin.list");
    const names = new Set();
    const add = (x) => {
      if (!x || !x.name) return;
      if ((x.category || "").includes("provider") || x.name.startsWith("provider-")) names.add(x.name);
    };
    for (const x of (v.registry || [])) add(x);
    for (const x of (v.live || [])) add(x);
    providers = [...names].sort();
    return providers;
  }

  async function refreshModels() {
    const provider = $("#cfg-provider").value;
    const baseUrl = ($("#cfg-base-url").value || "").trim();
    const model = ($("#cfg-model").value || "").trim();
    const apiKey = ($("#cfg-provider-key")?.value || "").trim();
    $("#cfg-models-hint").textContent = "正在读取模型列表…";
    try {
      const v = await rpc("provider.models", { provider, base_url: baseUrl, model, api_key: apiKey }, 45000);
      cfgModels = [...new Set(Array.isArray(v.models) ? v.models : [])].sort();
      renderModelList();
      if (v.error) {
        $("#cfg-models-hint").textContent = "无法读取模型列表（可手动填写模型名）";
        setSettingsStatus("模型列表：" + v.error, "warn");
      } else {
        $("#cfg-models-hint").textContent = `${cfgModels.length} 个模型，可直接输入或从列表选择`;
      }
    } catch (e) {
      cfgModels = [];
      renderModelList();
      $("#cfg-models-hint").textContent = "无法读取模型列表（可手动填写模型名）";
      setSettingsStatus("模型列表失败：" + e.message, "err");
    }
  }

  function setPluginStatus(text, kind) {
    const el = $("#plugin-status");
    if (!el) return;
    el.textContent = text || "";
    el.style.color = kind === "err" ? "var(--danger)" : kind === "ok" ? "var(--accent)" : "var(--muted)";
  }

  function pluginLive(name) {
    return (pluginData.live || []).find((x) => x.name === name) || {};
  }

  function pluginRegistry(name) {
    return (pluginData.registry || []).find((x) => x.name === name) || null;
  }

  async function refreshPlugins() {
    const v = await rpc("plugin.list", {}, 15000);
    pluginData = { registry: v.registry || [], live: v.live || [] };
    renderPluginNav();
    renderPluginList();
  }

  function renderPluginNav() {
    const nav = $("#plugin-nav");
    if (!nav) return;
    nav.innerHTML = "";
    const regs = [...(pluginData.registry || [])].sort((a, b) => String(a.name).localeCompare(String(b.name)));
    if (!regs.length) {
      const d = document.createElement("div");
      d.className = "nav-foot";
      d.textContent = "尚无已登记插件";
      nav.appendChild(d);
      return;
    }
    for (const r of regs) {
      const b = document.createElement("button");
      b.className = "nav-item plugin-nav-item";
      b.textContent = `${r.enabled === false ? "○" : "●"} ${r.name}`;
      b.title = `${r.name} · ${r.category || "plugin"} · ${r.enabled === false ? "已停用" : "已启用"}`;
      b.onclick = () => showPluginDetail(r.name);
      nav.appendChild(b);
    }
  }

  function renderPluginList() {
    const box = $("#plugin-list");
    if (!box) return;
    box.innerHTML = "";
    const regs = [...(pluginData.registry || [])].sort((a, b) => String(a.name).localeCompare(String(b.name)));
    if (!regs.length) {
      box.innerHTML = '<div class="plugin-empty">没有已登记插件。</div>';
      return;
    }
    for (const r of regs) {
      const live = pluginLive(r.name);
      const enabled = r.enabled !== false;
      const startError = live.start_error;
      const row = document.createElement("div");
      row.className = "plugin-row";
      const info = document.createElement("div");
      info.className = "plugin-info";
      info.innerHTML = `<div><strong>${esc(r.name)}</strong> <span class="tag">${esc(r.category || "plugin")}</span></div>
        <div class="plugin-meta">${enabled ? (live.state === "ready" ? "运行中" : startError ? `启动失败（${esc(startError.attempts)} 次）` : "按需启动") : "已停用"} · ${esc((r.blake3 || "").slice(0, 12))}</div>
        <code>${esc(r.program || "")}</code>`;
      const acts = document.createElement("div");
      acts.className = "plugin-actions";
      const detail = document.createElement("button");
      detail.textContent = "详情";
      detail.onclick = () => showPluginDetail(r.name);
      const toggle = document.createElement("button");
      toggle.textContent = enabled ? "停用" : "启用";
      toggle.className = enabled ? "ghost" : "primary";
      toggle.onclick = () => togglePlugin(r.name, enabled);
      acts.appendChild(detail);
      acts.appendChild(toggle);
      row.appendChild(info);
      row.appendChild(acts);
      box.appendChild(row);
    }
  }

  async function runPluginSelftest() {
    setPluginStatus("正在启动自检插件…", "warn");
    try {
      const v = await rpc("plugin.selftest", {}, 30000);
      const job = v.job || {};
      const jobText = job.in_job
        ? ` · Job pid ${job.pid ?? "?"} 活动 ${job.active_processes ?? "?"}/${job.active_process_limit ?? "无上限"} · 累计 ${job.total_processes ?? "?"} / 终止 ${job.total_terminated_processes ?? "?"}`
        : "";
      const evidence = ` · reaped ${v.reaped ?? 0} · closed ${v.closed_attempts ?? 0}`;
      if (v.ok) {
        setPluginStatus(`插件自检通过（${v.elapsed_ms} ms）${jobText}${evidence}`, "ok");
      } else {
        setPluginStatus(`插件自检失败：${v.error || "未知错误"}${jobText}${evidence}`, "err");
      }
      await refreshPlugins();
    } catch (e) {
      setPluginStatus(`插件自检失败：${e.message}`, "err");
    }
  }

  async function togglePlugin(name, enabled) {
    setPluginStatus(`${enabled ? "正在停用" : "正在启用"} ${name}…`, "warn");
    try {
      await rpc(enabled ? "plugin.disable" : "plugin.enable", { name });
      setPluginStatus(`${name} 已${enabled ? "停用" : "启用"}（运行进程已同步）`, "ok");
      await refreshPlugins();
      if (pluginDetailName === name) showPluginDetail(name);
    } catch (e) {
      setPluginStatus(`操作失败：${e.message}`, "err");
    }
  }

  async function installPlugin() {
    const path = ($("#plugin-install-path").value || "").trim();
    if (!path) {
      setPluginStatus("请填写插件目录绝对路径", "err");
      return;
    }
    setPluginStatus("正在安装…", "warn");
    try {
      const v = await rpc("plugin.install", { path }, 30000);
      const name = (v.installed && v.installed.name) || path;
      setPluginStatus(`已安装 ${name}`, "ok");
      $("#plugin-install-path").value = "";
      await refreshPlugins();
    } catch (e) {
      setPluginStatus(`安装失败：${e.message}`, "err");
    }
  }

  function showSettingsView(name) {
    for (const el of document.querySelectorAll(".settings-view")) el.classList.add("hidden");
    const view = $(`#view-${name}`);
    if (view) view.classList.remove("hidden");
    for (const b of document.querySelectorAll(".settings-nav .nav-item[data-view]")) {
      b.classList.toggle("active", b.dataset.view === name);
    }
    $("#plugin-nav")?.querySelectorAll(".plugin-nav-item").forEach((b) => b.classList.remove("active"));
    const titles = { general: "设置", plugins: "插件管理", plugin: "插件详情", database: "数据库管理", search: "检索" };
    $("#settings-title").textContent = titles[name] || "设置";
    const subtitles = {
      general: "保存后通过 config.set 提交给内核；工作区改动在下次启动 serve 时生效。",
      plugins: "插件来自内核登记表；安装会登记清单，启停会同步运行进程。",
      plugin: "设置项由插件在 plugin.json 里声明，内核原样转述；安装新插件无需改前端。",
    };
    $("#settings-subtitle").textContent = subtitles[name] || subtitles.general;
    if (name !== "plugin") pluginDetailName = "";
    if (name === "database") refreshLibs();
    if (name === "search") { refreshDiag(); }
  }

  // 按点号路径把值写进嵌套对象：`guide.model` → {guide:{model:...}}
  function setPath(obj, path, value) {
    const parts = String(path).split(".");
    let cur = obj;
    for (let i = 0; i < parts.length - 1; i++) {
      if (!cur[parts[i]] || typeof cur[parts[i]] !== "object") cur[parts[i]] = {};
      cur = cur[parts[i]];
    }
    cur[parts[parts.length - 1]] = value;
    return obj;
  }

  function fieldInputId(f) {
    return "ps-" + String(f.key || "").replace(/[^a-zA-Z0-9_-]/g, "_");
  }

  // 渲染一个声明字段；TUI/WebUI 都只认 bool/int/number/string/enum 五种类型。
  function pluginFieldHtml(f, value, models) {
    const id = fieldInputId(f);
    const label = esc(f.label || f.key || "?");
    const desc = f.description ? `<span class="form-hint">${esc(f.description)}</span>` : "";
    const type = f.type || "string";
    if (type === "bool") {
      return `<label class="check-row"><input id="${id}" type="checkbox" ${value ? "checked" : ""}> ${label}</label>${desc}`;
    }
    if (type === "enum") {
      const opts = (f.options || []).map((o) =>
        `<option value="${esc(o)}" ${o === value ? "selected" : ""}>${esc(o)}</option>`).join("");
      return `<label>${label}<select id="${id}">${opts}</select></label>${desc}`;
    }
    const attrs = [
      f.min !== undefined && f.min !== null ? `min="${f.min}"` : "",
      f.max !== undefined && f.max !== null ? `max="${f.max}"` : "",
      f.step !== undefined && f.step !== null ? `step="${f.step}"` : "",
    ].join(" ");
    if (type === "int" || type === "number") {
      return `<label>${label}<input id="${id}" type="number" ${attrs} value="${esc(value ?? f.default ?? "")}"></label>${desc}`;
    }
    // options_source == "models"：下拉来自本地模型服务，同时保留手动输入（模型名可能是服务没报的）。
    if (f.options_source === "models") {
      const list = Array.isArray(models) ? models : [];
      const current = value === null || value === undefined ? "" : String(value);
      let opts = `<option value=""${current === "" ? " selected" : ""}>（跟随当前模型）</option>`;
      for (const m of list) {
        opts += `<option value="${esc(m)}"${m === current ? " selected" : ""}>${esc(m)}</option>`;
      }
      if (current && !list.includes(current)) {
        opts += `<option value="${esc(current)}" selected>${esc(current)}（自定义）</option>`;
      }
      const hint = list.length
        ? `<span class="form-hint">本地模型服务返回 ${list.length} 个模型；选下拉即填入下方输入框，也可直接键入</span>`
        : `<span class="form-hint">模型列表不可用，请直接键入模型名</span>`;
      return `<label>${label}<select id="${id}-pick">${opts}</select>` +
        `<input id="${id}" type="text" placeholder="${esc(f.placeholder || "")}" value="${esc(current)}"></label>${desc}${hint}`;
    }
    const kind = f.secret ? "password" : "text";
    return `<label>${label}<input id="${id}" type="${kind}" placeholder="${esc(f.placeholder || "")}" value="${esc(value ?? "")}"></label>${desc}`;
  }

  /// 下拉选中后写进同名输入框：保存逻辑只读输入框，避免两处取值打架。
  function wirePluginPickers(fields) {
    for (const f of fields) {
      if (f.options_source !== "models") continue;
      const pick = document.getElementById(`${fieldInputId(f)}-pick`);
      const input = document.getElementById(fieldInputId(f));
      if (!pick || !input) continue;
      pick.onchange = () => { input.value = pick.value; };
    }
  }

  function readFieldInput(f) {
    const el = document.getElementById(fieldInputId(f));
    if (!el) return { value: f.default };
    if (f.type === "bool") return { value: el.checked };
    if (f.type === "int") {
      const n = Number(el.value);
      if (!Number.isInteger(n)) throw new Error(`${f.label} 必须是整数`);
      return { value: n };
    }
    if (f.type === "number") {
      const n = Number(el.value);
      if (!Number.isFinite(n)) throw new Error(`${f.label} 必须是数字`);
      return { value: n };
    }
    return { value: el.value };
  }

  function pluginCommandInputId(command) {
    return "pc-" + String(command).replace(/[^a-zA-Z0-9_-]/g, "_");
  }

  function kbCrashHint(command, message) {
    if (!String(command || "").startsWith("kb")) return "";
    const text = String(message || "");
    if (!/(plugin crashed|退出码\s*5|exit code\s*5|ERROR_ACCESS_DENIED|spawn 通道不可用|spawn channel unavailable|未就绪|not ready)/i.test(text)) return "";
    return "知识库插件可能已闪退。已入库内容会保留；请重启内核（桌面端关闭并重新打开 FeatherAgent）后继续，建议每批不超过 50 个文件。";
  }

  function kbEmptyHint(command, text) {
    if (command !== "kb-stats" || String(text || "").trim()) return "";
    return "知识库没有返回统计信息，插件可能已闪退。已入库内容会保留；请重启内核后重试。";
  }

  async function runPluginCommand(command, args, opts = {}) {
    const st = document.getElementById("plugin-command-status");
    const out = document.getElementById("plugin-command-result");
    if (!opts.quiet) {
      if (st) { st.textContent = `正在执行 /${command}…`; st.className = "form-hint"; }
      if (out) out.textContent = "";
    }
    try {
      const params = { command, args: String(args || "") };
      if (current) params.session = current;
      const v = await rpc("plugin.command", params, 180000);
      const rawText = v && v.result && typeof v.result.text === "string"
        ? v.result.text
        : JSON.stringify(v && v.result ? v.result : v, null, 2);
      const emptyHint = kbEmptyHint(command, rawText);
      const text = emptyHint || rawText;
      if (!opts.quiet) {
        if (out) out.textContent = text;
        if (st) {
          st.textContent = emptyHint ? `/${command} 没有返回统计信息` : `/${command} 已执行`;
          st.className = emptyHint ? "form-hint err" : "form-hint ok";
        }
      }
      return { ok: true, text, warn: Boolean(emptyHint) };
    } catch (e) {
      const hint = kbCrashHint(command, e.message);
      const text = hint ? `${e.message}\n\n${hint}` : e.message;
      if (!opts.quiet) {
        if (out) out.textContent = text;
        if (st) { st.textContent = `/${command} 失败：${e.message}`; st.className = "form-hint err"; }
      }
      return { ok: false, text, crash: Boolean(hint) };
    }
  }

  async function uploadKbFile(file, opts = {}) {
    const st = document.getElementById("plugin-command-status");
    const out = document.getElementById("plugin-command-result");
    if (file.size > 8 * 1024 * 1024) {
      const msg = `${file.name} 超过 8 MiB，kb 不接受`;
      if (!opts.quiet && st) { st.textContent = msg; st.className = "form-hint err"; }
      return { ok: false, text: msg };
    }
    if (!opts.quiet && st) { st.textContent = `正在上传 ${file.name}…`; st.className = "form-hint"; }
    try {
      const data = await readFileBase64(file);
      const params = { name: file.name, data_base64: data };
      if (current) params.session = current;
      const v = await httpRpc("file.attach", params, 60000);
      return await runPluginCommand("kb-add", current ? (v.rel || v.path) : v.path, { quiet: true });
    } catch (e) {
      const msg = `上传失败：${e.message}`;
      if (!opts.quiet) {
        if (st) { st.textContent = msg; st.className = "form-hint err"; }
        if (out) out.textContent = "";
      }
      return { ok: false, text: msg };
    }
  }

  /// 多文件选择只负责排队；file.attach 与 kb-add 必须逐个 await，
  /// 避免多个 embedding/索引写入并发把 kb 进程或 index.json 打坏。
  let kbQueueBusy = false;
  async function uploadKbFiles(files) {
    const list = Array.from(files || []);
    if (!list.length || kbQueueBusy) return;
    kbQueueBusy = true;
    const st = document.getElementById("plugin-command-status");
    const out = document.getElementById("plugin-command-result");
    const btn = document.getElementById("kb-file-add");
    if (btn) btn.disabled = true;
    if (out) out.textContent = "";
    const lines = [];
    let ok = 0;
    let failed = 0;
    let crashed = false;
    try {
      for (let i = 0; i < list.length; i++) {
        const file = list[i];
        if (st) {
          st.textContent = `队列 ${i + 1}/${list.length}：正在上传 ${file.name}…`;
          st.className = "form-hint";
        }
        const r = await uploadKbFile(file, { quiet: true });
        if (r.ok) {
          ok += 1;
          lines.push(`[${i + 1}/${list.length}] 已加入：${file.name}\n${r.text}`);
        } else {
          failed += 1;
          if (r.crash) crashed = true;
          lines.push(`[${i + 1}/${list.length}] 失败：${file.name}\n${r.text}`);
        }
        if (out) out.textContent = lines.join("\n\n");
      }
      if (st) {
        st.textContent = `队列完成：成功 ${ok}，失败 ${failed}` +
          (crashed ? "；kb 可能已闪退，请重启内核后继续" : "");
        st.className = failed ? "form-hint err" : "form-hint ok";
      }
    } finally {
      kbQueueBusy = false;
      if (btn) btn.disabled = false;
    }
  }

  async function savePluginSettings(name) {
    if (!pluginSettings || pluginSettings.name !== name) return;
    const patch = {};
    for (const f of pluginSettings.fields) {
      const path = f.path && String(f.path).trim() ? f.path.trim()
        : `${pluginSettings.root}.${f.key}`;
      setPath(patch, path, readFieldInput(f).value);
    }
    try {
      await rpc("config.set", { patch }, 15000);
      const st = document.getElementById("plugin-settings-status");
      if (st) { st.textContent = `已保存 ${name} 的设置`; st.className = "form-hint ok"; }
      cfg = await rpc("config.get", {}, 15000);
    } catch (e) {
      const st = document.getElementById("plugin-settings-status");
      if (st) { st.textContent = "保存失败：" + e.message; st.className = "form-hint err"; }
    }
  }

  async function showPluginDetail(name) {
    const r = pluginRegistry(name);
    if (!r) return;
    const live = pluginLive(name);
    const m = live.manifest || {};
    pluginDetailName = name;
    showSettingsView("plugin");
    $("#settings-title").textContent = `插件 · ${name}`;
    $("#plugin-nav")?.querySelectorAll(".plugin-nav-item").forEach((b) => {
      b.classList.toggle("active", b.textContent.includes(name));
    });
    const enabled = r.enabled !== false;
    const caps = Array.isArray(m.capabilities) ? m.capabilities : [];
    const perms = Array.isArray(m.permissions) ? m.permissions : [];
    const lastExit = live.last_exit ? JSON.stringify(live.last_exit) : "-";
    const startError = live.start_error
      ? `${live.start_error.attempts} 次 / ${live.start_error.error}${live.start_failure ? ` / child_closed=${live.start_failure.child_closed}` : ""}`
      : "-";
    const head = `
      <div class="settings-section">
        <div class="section-title">插件清单</div>
        <div class="plugin-detail-head">
          <div><h3>${esc(name)}</h3><p class="warn">${esc(name)} · ${esc(r.category || "plugin")} · 版本 ${esc(m.version || "未运行/未读取")} · ${enabled ? "已启用" : "已停用"}</p></div>
          <button id="btn-plugin-detail-toggle" class="${enabled ? "ghost" : "primary"}">${enabled ? "停用" : "启用"}</button>
        </div>
        <div class="kv-grid">
          <div><span>API</span><code>${esc(m.api || "-")}</code></div>
          <div><span>live</span><code>${esc(live.state || "stopped")}</code></div>
          <div><span>capabilities</span><code>${esc(caps.join(", ") || "-")}</code></div>
          <div><span>permissions</span><code>${esc(perms.join(", ") || "-")}</code></div>
          <div class="wide"><span>program</span><code>${esc(r.program || "-")}</code></div>
          <div class="wide"><span>blake3</span><code>${esc(r.blake3 || "-")}</code></div>
          <div class="wide"><span>last_exit</span><code>${esc(lastExit)}</code></div>
          <div class="wide"><span>start_error</span><code>${esc(startError)}</code></div>
        </div>
      </div>`;

    // 插件声明了设置项 → 渲染它自己的表单；没声明就只有清单页。
    let settings = null;
    try {
      settings = await rpc("plugin.settings", { name }, 15000);
    } catch (e) {
      settings = null;
    }
    pluginSettings = settings;
    let form = "";
    if (settings && Array.isArray(settings.fields) && settings.fields.length) {
      // 模型类字段的候选来自本地模型服务；前端统一取一次，所有字段共用。
      let models = [];
      if (settings.fields.some((f) => f.options_source === "models")) {
        try {
          const mv = await rpc("provider.models", {}, 45000);
          models = Array.isArray(mv.models) ? mv.models : [];
        } catch (e) {
          models = [];
        }
      }
      const rows = settings.fields.map((f) => {
        const v = (settings.values || {})[f.key];
        return pluginFieldHtml(f, v === null || v === undefined ? f.default : v, models);
      }).join("");
      form = `
      <div class="settings-section">
        <div class="section-title">${esc(settings.title || "插件设置")}</div>
        ${settings.description ? `<p class="warn">${esc(settings.description)}</p>` : ""}
        <div class="settings-grid">${rows}</div>
        <div class="settings-actions">
          <span id="plugin-settings-status" class="hint"></span>
          <button id="btn-plugin-settings-save" class="primary">保存插件设置</button>
        </div>
      </div>`;
    }
    // 插件声明的 TUI 命令在 WebUI 也能执行：kb、search 等插件不必再要求用户开 TUI。
    const commands = enabled && Array.isArray(r.tui_commands) ? r.tui_commands : [];
    let commandPanel = "";
    if (commands.length) {
      const rows = commands.map((cmd) => {
        const id = pluginCommandInputId(cmd.name);
        const needsArg = !["kb-list", "kb-stats", "kb-export"].includes(cmd.name);
        const placeholder = cmd.name === "kb-add"
          ? "工作区相对路径，如 notes.md"
          : cmd.name === "kb-search" ? "检索关键词"
          : cmd.name === "kb-import" ? "备份 JSON 路径（留空用 kb-export.json）"
          : "参数（字符串）";
        return `<div class="plugin-command-row">
          <div><code>/${esc(cmd.name)}</code><span class="form-hint">${esc(cmd.description || "")}</span></div>
          ${needsArg ? `<input id="${id}" placeholder="${esc(placeholder)}">` : ""}
          <button type="button" data-plugin-command="${esc(cmd.name)}">执行</button>
        </div>`;
      }).join("");
      const upload = name === "kb" ? `
        <div class="plugin-command-upload">
          <label>选择本地文件（可多选）加入知识库<input type="file" id="kb-file-input" multiple></label>
          <button type="button" id="kb-file-add">上传并加入队列</button>
          <p class="form-hint">建库或追加资料后，如首次提问提示“spawn 通道不可用”，关闭并重新打开 FeatherAgent 即可恢复；知识库和历史不会丢失。大规模建库（数百文件）时 kb 可能因长时 embedding 负载闪退，建议每批不超过 50 个文件；闪退后重启内核继续即可，已入库内容保留。</p>
        </div>` : "";
      commandPanel = `
      <div class="settings-section">
        <div class="section-title">插件命令</div>
        <p class="warn">${name === "kb" ? "可直接上传文件或调用 /kb-* 命令；路径相对当前项目工作区。" : "这些命令由插件声明，经内核 plugin.command 转述。"}</p>
        ${upload}
        <div class="plugin-command-list">${rows}</div>
        <div id="plugin-command-status" class="form-hint"></div>
        <pre id="plugin-command-result" class="kb-result"></pre>
      </div>`;
    }
    $("#plugin-detail").innerHTML = head + form + commandPanel;
    if (settings && Array.isArray(settings.fields)) wirePluginPickers(settings.fields);
    if (commands.length) {
      document.querySelectorAll("[data-plugin-command]").forEach((btn) => {
        btn.onclick = () => {
          const command = btn.dataset.pluginCommand;
          const input = document.getElementById(pluginCommandInputId(command));
          runPluginCommand(command, input ? input.value : "");
        };
      });
      const fileInput = document.getElementById("kb-file-input");
      const fileBtn = document.getElementById("kb-file-add");
      if (fileBtn) fileBtn.onclick = () => fileInput.click();
      if (fileInput) fileInput.onchange = async () => {
        const files = fileInput.files;
        if (!files || !files.length) return;
        await uploadKbFiles(files);
        fileInput.value = "";
      };
    }
    const detailToggle = $("#btn-plugin-detail-toggle");
    if (detailToggle) detailToggle.onclick = () => togglePlugin(name, enabled);
    const save = document.getElementById("btn-plugin-settings-save");
    if (save) save.onclick = () => savePluginSettings(name);
  }

  async function openSettings() {
    setSettingsStatus("正在读取配置…", "warn");
    $("#settings-page").classList.remove("hidden");
    $("#btn-settings-save").disabled = true;
    $("#btn-settings-refresh").disabled = true;
    try {
      cfg = await rpc("config.get", {}, 15000);
      providers = await loadProviders();
      const sel = $("#cfg-provider");
      sel.innerHTML = "";
      const names = providers.slice();
      if (cfg.provider_plugin && !names.includes(cfg.provider_plugin)) names.unshift(cfg.provider_plugin);
      for (const n of names) {
        const o = document.createElement("option");
        o.value = n;
        o.textContent = n;
        sel.appendChild(o);
      }
      sel.value = cfg.provider_plugin || "provider-mock";
      $("#cfg-base-url").value = cfg.base_url || "http://127.0.0.1:11434";
      $("#cfg-provider-key").value = cfg.provider_api_key || "";
      $("#cfg-model").value = cfg.model || "qwen2.5:7b";
      syncModelSelect();
      $("#cfg-temperature").value = String(cfg.temperature ?? 0.7);
      $("#cfg-context-window").value = String(cfg.context_window ?? 16384);
      $("#cfg-max-turns").value = String(cfg.max_turns ?? 6);
      $("#cfg-auto-allow-safe").checked = cfg.auto_allow_safe !== false;
      $("#cfg-workspace-root").value = cfg.workspace_root || "";
      syncTemperature();
      try {
        await refreshPlugins();
      } catch (e) {
        setPluginStatus("读取插件失败：" + e.message, "err");
      }
      showSettingsView("general");
      setSettingsStatus("");
      $("#btn-settings-save").disabled = false;
      $("#btn-settings-refresh").disabled = false;
      await refreshModels();
    } catch (e) {
      $("#btn-settings-save").disabled = false;
      $("#btn-settings-refresh").disabled = false;
      setSettingsStatus("读取配置失败：" + e.message, "err");
    }
  }

  function closeSettings() {
    $("#settings-page").classList.add("hidden");
    pluginDetailName = "";
    showSettingsView("general");
  }

  async function saveSettings() {
    const model = ($("#cfg-model").value || "").trim();
    const baseUrl = ($("#cfg-base-url").value || "").trim();
    const temperature = Number($("#cfg-temperature").value || 0);
    const contextWindow = Number($("#cfg-context-window").value || 16384);
    const maxTurns = Number($("#cfg-max-turns").value || 6);
    if (!model || !baseUrl) {
      setSettingsStatus("模型名和 Base URL 不能为空", "err");
      return;
    }
    if (!Number.isFinite(temperature) || temperature < 0 || temperature > 2) {
      setSettingsStatus("温度必须在 0.00–2.00 之间", "err");
      return;
    }
    setSettingsStatus("正在提交给内核…", "warn");
    try {
      const v = await rpc("config.set", { patch: {
        provider_plugin: $("#cfg-provider").value,
        base_url: baseUrl,
        provider_api_key: ($("#cfg-provider-key").value || "").trim(),
        model,
        temperature,
        context_window: contextWindow,
        max_turns: maxTurns,
        workspace_root: ($("#cfg-workspace-root").value || "").trim(),
        auto_allow_safe: $("#cfg-auto-allow-safe").checked,
      }});
      cfg = v.config || cfg;
      setSettingsStatus("已保存并应用，下一轮推理使用新配置", "ok");
      addMessage("system", `配置已应用：${cfg.provider_plugin} / ${cfg.model} / T=${cfg.temperature}`);
      // 模型可能换了：重新检测思考支持，决定开关是否显示
      await refreshThinkToggle();
      // 上下文面板在下一轮 chat.finished 后刷新；此处不阻塞设置保存。
    } catch (e) {
      setSettingsStatus("保存失败：" + e.message, "err");
    }
  }

  function openWs() {
    return new Promise((resolve, reject) => {
      let settled = false;
      ws = new WebSocket(`ws://${location.host}/ws?token=${encodeURIComponent(token)}`);
      ws.onopen = () => { settled = true; resolve(); };
      ws.onerror = () => { if (!settled) reject(new Error("WS 连接失败")); };
      ws.onclose = () => {
        $("#conn").textContent = "WS 已断开（刷新页面重连）";
        for (const [, p] of pending) {
          clearTimeout(p.timer);
          p.reject(new Error("WS 已断开"));
        }
        pending.clear();
        ws = null;
      };
      ws.onmessage = (ev) => {
        let v;
        try { v = JSON.parse(ev.data); } catch { return; }
        if (v.id !== undefined && pending.has(v.id)) {
          const p = pending.get(v.id);
          pending.delete(v.id);
          clearTimeout(p.timer);
          if (v.error) p.reject(new Error(v.error.message || "RPC 错误"));
          else p.resolve(v.result);
          return;
        }
        handleNotification(v);
      };
      setTimeout(() => { if (!settled) reject(new Error("WS 握手超时")); }, 3000);
    });
  }

  function openSse() {
    const es = new EventSource("/events?token=" + encodeURIComponent(token));
    es.onopen = () => { $("#conn").textContent = "已连接内核（HTTP/SSE 回退）"; };
    es.onerror = () => { $("#conn").textContent = "SSE 重连中…"; };
    es.onmessage = (ev) => {
      let v;
      try { v = JSON.parse(ev.data); } catch { return; }
      handleNotification(v);
    };
  }


  // ---------------- 侧栏两态 ----------------

  function bindSidebar() {
    const mainEl = document.querySelector("main");
    const side = $("#sidebar");

    // 默认收起，和 Ollama 打开时一致；展开状态记在本地
    if (localStorage.getItem("fa-side-open") === "1") {
      side.classList.remove("collapsed");
      mainEl.classList.remove("rail");
    }
    if (!mainEl.classList.contains("rail")) mainEl.classList.add("rail");

    const toggle = () => {
      side.classList.toggle("collapsed");
      const open = !side.classList.contains("collapsed");
      mainEl.classList.toggle("rail", !open);
      localStorage.setItem("fa-side-open", open ? "1" : "0");
    };
    $("#btn-side-toggle").onclick = toggle;
    $("#btn-new-icon").onclick = createSession;
  }

  // ---------------- 数据库快速开关 ----------------

  async function openKbPop() {
    $("#plus-menu").classList.add("hidden");
    $("#kb-pop").classList.remove("hidden");
    await refreshKbPop();
  }

  async function refreshKbPop() {
    try {
      const cfg = await rpc("config.get");
      $("#kb-master").checked = !!cfg.kb_enabled;

      const d = await rpc("kb.libs.list");
      const libs = d.libraries || [];
      const box = $("#kb-pop-libs");
      if (!libs.length) {
        box.innerHTML = '<div class="kb-lib-row" style="opacity:.6">还没有分类，去设置里添加</div>';
        return;
      }
      box.innerHTML = libs.map((l, i) =>
        '<div class="kb-lib-row">' +
          '<span class="kb-lib-name">' + esc(l.name) + '</span>' +
          '<span class="kb-lib-chunks">' + (l.exists ? l.chunks + " 段" : "空") + '</span>' +
          '<label class="switch">' +
            '<input type="checkbox" data-lib="' + i + '"' + (l.enabled ? " checked" : "") + '>' +
            '<span class="slider"></span>' +
          '</label>' +
        '</div>').join("");

      box.querySelectorAll('input[data-lib]').forEach(cb => {
        cb.onchange = async () => {
          const name = libs[parseInt(cb.dataset.lib, 10)].name;
          cb.disabled = true;
          try {
            await rpc("kb.libs.toggle", { name: name, enabled: cb.checked });
            $("#kb-pop-hint").textContent =
              "已更新：" + name + (cb.checked ? " 已启用" : " 已停用");
          } catch (e) {
            cb.checked = !cb.checked;
            $("#kb-pop-hint").textContent = "切换失败：" + e.message;
          } finally { cb.disabled = false; }
        };
      });
    } catch (e) {
      $("#kb-pop-hint").textContent = "读取失败：" + e.message;
    }
  }

  function bindKbPop() {
    $("#kb-master").onchange = async (e) => {
      const on = e.target.checked;
      try {
        await rpc("config.set", { kb_enabled: on });
        $("#kb-pop-hint").textContent = on
          ? "知识库已开启，对话将自动引用库内容"
          : "知识库已关闭，对话不再引用库内容";
      } catch (err) {
        e.target.checked = !on;
        $("#kb-pop-hint").textContent = "保存失败：" + err.message;
      }
    };

    // 点外部关闭
    document.addEventListener("click", (e) => {
      const pop = $("#kb-pop");
      if (pop.classList.contains("hidden")) return;
      if (!pop.contains(e.target) && !e.target.closest('[data-act="kb"]')) {
        pop.classList.add("hidden");
      }
    });
  }



  // ---------------- 本机文件夹选择 ----------------

  let fsCurrent = "";
  let fsParent = null;

  async function fsLoad(path) {
    const list = $("#fs-list");
    list.innerHTML = '<div class="fs-row" style="opacity:.5">读取中…</div>';
    try {
      const d = await rpc("fs.list", { path: path });
      fsCurrent = d.path || "";
      fsParent = d.parent;
      $("#fs-path").textContent = fsCurrent || "选择磁盘";
      $("#btn-fs-up").disabled = !fsParent;

      if (!d.entries.length) {
        list.innerHTML = '<div class="fs-row" style="opacity:.5">（空目录）</div>';
        return;
      }
      list.innerHTML = d.entries.map(e =>
        '<div class="fs-row ' + (e.is_dir ? "dir" : "file") + '" data-path="' +
          esc(e.path) + '" data-dir="' + (e.is_dir ? "1" : "0") + '">' +
          '<span class="fs-ico">' + (e.is_dir ? "▸" : "·") + '</span>' +
          '<span class="fs-name">' + esc(e.name) + '</span>' +
          (e.size ? '<span class="fs-size">' + Math.round(e.size / 1024) + ' KB</span>' : '') +
        '</div>').join("");

      list.querySelectorAll('.fs-row[data-dir="1"]').forEach(row => {
        row.onclick = () => fsLoad(row.dataset.path);
      });
    } catch (e) {
      list.innerHTML = '<div class="fs-row" style="color:var(--error)">' +
        esc(e.message) + '</div>';
    }
  }

  function bindFsPicker() {
    const modal = $("#fs-modal");
    if (!modal) return;
    // 选中的路径写回哪个输入框：由触发「浏览」的按钮决定
    let pickTarget = "#lib-path";

    const open = async (target) => {
      pickTarget = target || "#lib-path";
      modal.classList.remove("hidden");
      await fsLoad("");
    };

    $("#btn-lib-browse").onclick = () => open("#lib-path");
    const kbSrcBrowse = $("#btn-kb-src-browse");
    if (kbSrcBrowse) kbSrcBrowse.onclick = () => open("#kb-src");
    $("#btn-fs-close").onclick = () => modal.classList.add("hidden");
    modal.onclick = (e) => { if (e.target === modal) modal.classList.add("hidden"); };

    $("#btn-fs-up").onclick = () => { if (fsParent) fsLoad(fsParent); };

    $("#btn-fs-pick").onclick = () => {
      if (!fsCurrent) { $("#hint").textContent = "请先进入一个文件夹"; return; }
      const input = $(pickTarget);
      if (input) input.value = fsCurrent;
      modal.classList.add("hidden");
    };

    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape") modal.classList.add("hidden");
    });
  }

  // ---------------- 加号菜单 ----------------

  function closePlus() {
    const m = $("#plus-menu");
    if (m) m.classList.add("hidden");
  }

  function bindPlus() {
    const menu = $("#plus-menu");
    const trigger = $("#btn-attach");
    if (!menu || !trigger) return;

    trigger.onclick = (e) => {
      e.stopPropagation();
      // 打开菜单时要先把数据库弹层收掉，否则两个会叠在一起
      const pop = $("#kb-pop");
      if (pop) pop.classList.add("hidden");
      menu.classList.toggle("hidden");
    };

    // 点菜单外部关闭。用冒泡阶段即可，trigger 自己 stopPropagation 了
    document.addEventListener("click", (e) => {
      if (menu.classList.contains("hidden")) return;
      if (!menu.contains(e.target) && e.target !== trigger) closePlus();
    });

    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape") closePlus();
    });

    menu.querySelectorAll(".pm-item").forEach(btn => {
      btn.onclick = () => {
        const act = btn.dataset.act;
        closePlus();
        switch (act) {
          case "attach":   $("#file-input").click(); break;
          case "kb":       openKbPop(); break;
          case "plugins":
            // 插件入口已从顶栏移除，直接打开设置页的插件视图
            openSettings();
            showSettingsView("plugins");
            break;
            break;
          case "mode":
            if ($("#btn-settings")) $("#btn-settings").click();
            break;
          case "compact":  compact(); break;
          case "fork":     fork(); break;
          case "quote":    $("#hint").textContent = "引用对话文件：暂未实现"; break;
          case "shot":     $("#hint").textContent = "截图提问：暂未实现"; break;
          case "experts":
          case "skills":   $("#hint").textContent = "该功能由原生版内核提供"; break;
          default: break;
        }
      };
    });
  }

  // ---------------- 布局与自适应 ----------------

  function bindLayout() {
    const box = $("#input");
    if (!box) return;
    // 高度跟着内容走，上限由 CSS 的 max-height 控制
    const fit = () => {
      box.style.height = "auto";
      box.style.height = Math.min(box.scrollHeight, window.innerHeight * 0.35) + "px";
    };
    box.addEventListener("input", fit);
    fit();
  }

  // ---------------- 数据库管理 ----------------

  async function refreshLibs() {
    const box = $("#lib-list");
    if (!box) return;
    box.innerHTML = '<div style="opacity:.6;font-size:12.5px">读取中…</div>';
    try {
      const d = await rpc("kb.libs.list");
      const libs = d.libraries || [];
      if (!libs.length) {
        box.innerHTML = '<div style="opacity:.6;font-size:12.5px">还没有分类</div>';
        return;
      }
      box.innerHTML = libs.map((l, i) =>
        '<div class="lib-item">' +
          '<label class="lib-switch">' +
            '<input type="checkbox" data-idx="' + i + '"' + (l.enabled ? " checked" : "") + '>' +
            '<span class="lib-name">' + esc(l.name) + '</span>' +
          '</label>' +
          '<div class="lib-meta">' +
            '<code>' + esc(l.path) + '</code>' +
            '<span class="lib-badge ' + (l.exists ? "ok" : "miss") + '">' +
              (l.exists ? l.chunks + " 片段" : "尚无索引") +
            '</span>' +
          '</div>' +
          '<button class="ghost lib-del" data-name="' + esc(l.name) + '" title="从列表移除（不删文件）">移除</button>' +
        '</div>').join("");

      const updated = $("#lib-updated");
      if (updated) {
        updated.textContent = "更新于 " +
          new Date().toLocaleTimeString("zh-CN", { hour12: false });
      }

      // 「创建索引」的目标分类下拉与列表同步
      const sel = $("#kb-target-lib");
      if (sel) {
        const prev = sel.value;
        sel.innerHTML = libs.map((l) =>
          '<option value="' + esc(l.name) + '">' + esc(l.name) +
          (l.exists ? "（" + l.chunks + " 片段）" : "（空）") + '</option>').join("");
        if ([...sel.options].some((o) => o.value === prev)) sel.value = prev;
      }

      box.querySelectorAll('input[type="checkbox"]').forEach(cb => {
        cb.onchange = async () => {
          const name = libs[parseInt(cb.dataset.idx, 10)].name;
          cb.disabled = true;
          try {
            await rpc("kb.libs.toggle", { name: name, enabled: cb.checked });
            await refreshKbPop();
          } catch (e) {
            cb.checked = !cb.checked;
            $("#hint").textContent = "切换失败：" + e.message;
          } finally { cb.disabled = false; }
        };
      });

      box.querySelectorAll(".lib-del").forEach(b => {
        b.onclick = async () => {
          try {
            await rpc("kb.libs.remove", { name: b.dataset.name });
            await refreshLibs();
            await refreshKbPop();
          } catch (e) { $("#hint").textContent = "移除失败：" + e.message; }
        };
      });
    } catch (e) {
      box.innerHTML = '<div style="color:var(--error);font-size:12.5px">读取失败：' + esc(e.message) + '</div>';
    }
  }

  function bindDatabase() {
    const btn = $("#btn-lib-add");
    if (!btn) return;
    btn.onclick = async () => {
      const name = ($("#lib-name").value || "").trim();
      const path = ($("#lib-path").value || "").trim();
      if (!name || !path) {
        $("#hint").textContent = "分类名称和目录都要填";
        return;
      }
      btn.disabled = true;
      try {
        await rpc("kb.libs.add", { name: name, path: path });
        $("#lib-name").value = "";
        $("#lib-path").value = "";
        await refreshLibs();
        await refreshKbPop();
      } catch (e) {
        $("#hint").textContent = "添加失败：" + e.message;
      } finally { btn.disabled = false; }
    };

    // ---------------- 创建索引 ----------------
    // kb.build 是后台子进程：进度通过 SSE 的 kb.build.log / kb.build.done
    // 事件回来，这里只负责发起点、展示日志、完成后刷新片段数。
    const buildBtn = $("#btn-kb-build");
    if (!buildBtn) return;
    const stopBtn = $("#btn-kb-build-stop");
    const logBox = $("#kb-build-log");
    let currentBuild = "";

    const setBuilding = (on) => {
      buildBtn.disabled = on;
      buildBtn.textContent = on ? "索引中…" : "开始建索引";
      if (stopBtn) stopBtn.classList.toggle("hidden", !on);
    };

    buildBtn.onclick = async () => {
      const src = ($("#kb-src").value || "").trim();
      const target = $("#kb-target-lib") ? $("#kb-target-lib").value : "";
      if (!src) { $("#hint").textContent = "先填源文档目录（可点「浏览…」选择）"; return; }
      if (!target) { $("#hint").textContent = "还没有分类，先在上方添加一个"; return; }
      // 目标分类的库目录：现场查一份配置，避免维护第二份状态
      let db = "";
      try {
        const d = await rpc("kb.libs.list");
        const lib = (d.libraries || []).find((l) => l.name === target);
        if (lib) db = lib.path;
      } catch { /* 查不到就让后端用默认库目录 */ }
      try {
        const v = await rpc("kb.build", { source: src, db: db });
        currentBuild = v.build || "";
        if (logBox) {
          logBox.classList.remove("hidden");
          logBox.textContent = "» 开始建索引：源 " + src + " → 分类 " + target +
            (db ? "（" + db + "）" : "") + "\n";
        }
        setBuilding(true);
        $("#hint").textContent = "索引任务已启动，进度见下方日志";
      } catch (e) {
        $("#hint").textContent = "启动失败：" + e.message;
      }
    };

    if (stopBtn) stopBtn.onclick = async () => {
      if (!currentBuild) return;
      try {
        await rpc("kb.build.stop", { build: currentBuild });
        $("#hint").textContent = "已请求停止索引任务";
      } catch (e) {
        $("#hint").textContent = "停止失败：" + e.message;
      }
    };

    // 子进程事件由 handleNotification 分发到这里
    window.__kbBuildLog = (line, done, ok) => {
      if (logBox) {
        logBox.classList.remove("hidden");
        logBox.textContent += line + "\n";
        logBox.scrollTop = logBox.scrollHeight;
      }
      if (done) {
        setBuilding(false);
        if ($("#hint")) $("#hint").textContent =
          ok ? "索引完成，片段数已刷新" : "索引任务异常结束，看日志定位问题";
        refreshLibs();
        refreshKbPop();
      }
    };
  }

  // ---------------- 检索测试与连接诊断 ----------------

  async function refreshDiag() {
    const online = $("#diag-online");
    if (!online) return;
    online.textContent = "检测中…";
    online.className = "diag-val";
    $("#diag-error").classList.add("hidden");

    try {
      const d = await rpc("llm.status", {}, 20000);
      $("#diag-url").textContent = d.base_url || "—";

      if (d.online) {
        online.textContent = "在线";
        online.classList.add("ok");
      } else {
        online.textContent = "离线";
        online.classList.add("off");
      }

      $("#diag-models").textContent =
        (d.models && d.models.length) ? d.models.join("、") : "（无）";

      const cur = (cfg && cfg.model) || "";
      let state = "未找到";
      if (d.model_present) state = d.model_loaded ? "已加载" : "已安装（首次提问需加载）";
      // 配置还没读到时也要给出模型状态，否则这一行只有个破折号，
      // 用户看不出到底是没配模型还是模型没装。
      $("#diag-model").textContent = cur ? cur + " · " + state : "（未读取配置）" + state;

      if (d.error) {
        const box = $("#diag-error");
        box.textContent = d.error;
        box.classList.remove("hidden");
      }
    } catch (e) {
      online.textContent = "检测失败";
      online.classList.add("off");
      const box = $("#diag-error");
      box.textContent = e.message;
      box.classList.remove("hidden");
    }
  }

  async function runSearchTest() {
    const q = ($("#search-q").value || "").trim();
    const box = $("#search-result");
    const meta = $("#search-meta");
    if (!q) { meta.textContent = "请输入关键词"; return; }

    meta.textContent = "检索中…";
    box.innerHTML = "";
    try {
      const d = await rpc("kb.search", { query: q, k: 8 }, 180000);
      const hits = d.hits || [];
      if (!d.enabled) {
        meta.textContent = "知识库未启用，或没有可用分类";
        return;
      }
      meta.textContent = "命中 " + hits.length + " 条" +
        (d.libraries && d.libraries.length ? "　来自：" + d.libraries.join("、") : "");

      if (!hits.length) {
        box.innerHTML = '<div class="search-empty">没有命中。可能是这条内容没入库，或关键词不匹配。</div>';
        return;
      }
      box.innerHTML = hits.map(h =>
        '<div class="search-hit">' +
          '<div class="search-hit-head">' +
            '<span class="search-rank">' + h.rank + '</span>' +
            '<span class="search-src">' + esc(h.breadcrumb || h.source) + '</span>' +
            '<span class="search-kind">' + esc(h.kind) + '</span>' +
            '<span class="search-score">' + h.score + '</span>' +
          '</div>' +
          '<div class="search-text">' + esc(h.text) + '</div>' +
        '</div>').join("");
    } catch (e) {
      meta.textContent = "检索失败：" + e.message;
    }
  }

  function bindSearchView() {
    const btn = $("#btn-search-run");
    if (!btn) return;
    btn.onclick = runSearchTest;
    $("#search-q").addEventListener("keydown", (e) => {
      if (e.key === "Enter") { e.preventDefault(); runSearchTest(); }
    });
    $("#btn-diag-refresh").onclick = refreshDiag;
  }

  function bindUi() {
    // 生成中点击 = 停止，空闲时点击 = 发送
    $("#btn-send").onclick = () => { if (isRunning()) cancel(); else send(); };
    $("#btn-attach").onclick = () => $("#file-input").click();
    $("#file-input").onchange = async (e) => {
      const files = Array.from(e.target.files || []);
      e.target.value = "";
      await attachFiles(files);
    };
    const el_btn_stop = $("#btn-stop");
    if (el_btn_stop) el_btn_stop.onclick = cancel;
    const el_btn_compact = $("#btn-compact");
    if (el_btn_compact) el_btn_compact.onclick = compact;
    const el_btn_fork = $("#btn-fork");
    if (el_btn_fork) el_btn_fork.onclick = fork;
    $("#btn-new").onclick = createSession;
    $("#btn-new-workspace").onclick = createWorkspace;
    $("#btn-settings").onclick = openSettings;
    // 顶栏插件按钮已移除（入口在加号菜单里），做判空避免残留引用崩溃
    if ($("#btn-plugins")) $("#btn-plugins").onclick = async () => {
      await openSettings();
      showSettingsView("plugins");
    };
    $("#btn-settings-close").onclick = closeSettings;
    $("#btn-settings-cancel").onclick = closeSettings;
    $("#btn-settings-save").onclick = saveSettings;
    $("#btn-settings-refresh").onclick = refreshModels;
    $("#btn-plugin-refresh").onclick = () => refreshPlugins().then(() => setPluginStatus("插件列表已刷新", "ok")).catch((e) => setPluginStatus("刷新失败：" + e.message, "err"));
    $("#btn-plugin-selftest").onclick = runPluginSelftest;
    $("#btn-plugin-install").onclick = installPlugin;
    $("#plugin-install-path").addEventListener("keydown", (e) => { if (e.key === "Enter") installPlugin(); });
    for (const b of document.querySelectorAll(".settings-nav .nav-item[data-view]")) {
      b.onclick = () => showSettingsView(b.dataset.view);
    }
    $("#cfg-provider").onchange = () => {
      const next = $("#cfg-provider").value;
      const cur = ($("#cfg-base-url").value || "").trim();
      if ((!cur || DEFAULT_BASE_SET.has(cur)) && PROVIDER_DEFAULT_BASE[next]) {
        $("#cfg-base-url").value = PROVIDER_DEFAULT_BASE[next];
      }
      refreshModels();
    };
    $("#cfg-base-url").onchange = refreshModels;
    $("#cfg-temperature").oninput = syncTemperature;
    $("#cfg-model-select").onchange = () => {
      const v = $("#cfg-model-select").value;
      if (v) $("#cfg-model").value = v;
    };
    $("#cfg-model").addEventListener("input", syncModelSelect);
    $("#btn-allow").onclick = () => answerConfirm(true);
    $("#btn-deny").onclick = () => answerConfirm(false);
    // 思考模式开关：只在支持思考的模型上可见（refreshThinkToggle 控制）
    const el_think = $("#btn-think");
    if (el_think) el_think.onclick = async () => {
      thinkOn = !thinkOn;
      el_think.classList.toggle("active", thinkOn);
      el_think.title = "深度思考：" + (thinkOn ? "已开启" : "关闭（点击开启）");
      $("#hint").textContent = thinkOn
        ? "深度思考已开启：回答前会先展示推理过程"
        : "深度思考已关闭";
    };
    $("#input").addEventListener("keydown", (e) => {
      if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); }
    });
    $("#new-id").addEventListener("keydown", (e) => { if (e.key === "Enter") createSession(); });
    window.addEventListener("keydown", (e) => {
      if (e.key !== "Escape") return;
      if ($("#settings-page").classList.contains("hidden")) return;
      if (pluginDetailName) { showSettingsView("plugins"); return; }
      closeSettings();
    });
  }

  (async () => {
    // 初始化链出错时如果不记录，错误会变成 unhandled rejection 被静默吞掉，
    // 表现成「页面能开但所有按钮都没反应」，极难排查。这里留一个可查的出口。
    try {
      bindUi();
  bindSidebar();
  bindKbPop();
  bindFsPicker();
  bindLayout();
  bindPlus();
  bindDatabase();
  bindSearchView();
    } catch (err) {
      window.__initError = (err && err.stack) || String(err);
      const el = document.getElementById("conn");
      if (el) el.textContent = "初始化失败：" + (err && err.message ? err.message : err);
      console.error("[init]", err);
    }
    try {
      await openWs();
      $("#conn").textContent = "已连接内核（WebSocket）";
    } catch {
      openSse();
      $("#conn").textContent = "WebSocket 不可用，回退 HTTP/SSE";
    }
    try {
      await rpc("initialize");
      cfg = await rpc("config.get").catch(() => null);
      await rpc("event.subscribe", { kinds: [] });
      refreshThinkToggle();   // 检测当前模型是否支持深度思考（不阻塞初始化）
      await refreshWorkspaces();
      await refreshSessions();
      if (sessions.length) await resume(sessions[0].id);
      else await createSession();
    } catch (e) {
      $("#conn").textContent = "初始化失败：" + e.message;
    }
  })();
})();
