// Самотесты: VENICE_SELFTEST=1 ./VeniceChat — печатает JSON со всеми проверками и выходит.
// VENICE_AGENTTEST="задание" — прогоняет модель в браузере на реальной задаче (тестовый чат удаляется).
// VENICE_EVAL=1 (или compare, или список id через запятую) — проверка качества ответов, см. static/eval.js.
enum SelfTest {
    static let evalScript = #"""
await new Promise(r => setTimeout(r, 2500));
await new Promise((ok, fail) => { const s = document.createElement("script"); s.src = "eval.js"; s.onload = ok; s.onerror = () => fail(new Error("eval.js не загрузился")); document.head.appendChild(s); });
const only = mode && mode !== "1" && mode !== "compare" ? mode.split(",") : null;
return JSON.stringify(await window.runEval({ compare: mode === "compare", only }), null, 1);
"""#

    static let agentScript = #"""
await new Promise(r => setTimeout(r, 2500));
const before = S.settings.browserTool;
S.settings.browserTool = !folder && !zipB64; setMode("chat"); newChat();
if (folder) S.pendingFolder = { path: folder, name: folder.split("/").pop() };
$("#input").value = task; autoGrow();
// в тесте на запросы разрешения отвечаем «запретить» (при VENICE_AGENTTEST_DENY); с папкой — «разрешить»
const iv = deny || folder || zipB64 ? setInterval(() => { for (const r of [...S.approvals.values()]) r(!deny); }, 300) : 0;
// VENICE_AGENTTEST_ZIP: архив прикладывается к заданию, как если бы его прислал пользователь
if (zipB64) await addFiles([new File([Uint8Array.from(atob(zipB64), c => c.charCodeAt(0))], zipTitle)]);
await send();
clearInterval(iv);
const m = S.chat.messages.at(-1);
const out = { steps: (m.steps || []).map(s => s.status + ": " + s.text), plan: m.plan || null, answer: (m.content || "").slice(0, 1500), error: m.error || null, usage: m.usage || null };
// что попало бы в готовый архив (до удаления чата — вместе с ним стирается и копия)
const wa = activeArchive(S.chat);
if (wa) { try { out.pack = (await packWork(wa.work.base, wa.work.root)).report; } catch (e) { out.pack = "ошибка: " + e.message; } }
for (const f of S.chat.messages.flatMap(m => m.files || [])) if (f.archive?.work) await fsApi("drop", { root: f.archive.work.base }).catch(() => {});
S.chat.deleted = true; await new Promise(r => setTimeout(r, 800)); await api.remove(S.chat.id); S.chats = S.chats.filter(c => c.id !== S.chat.id);
S.settings.browserTool = before; saveSettings();
return JSON.stringify(out);
"""#

    static let script = #"""
const r = {};
await new Promise(res => setTimeout(res, 1500));
try { localStorage.setItem("t", "1"); r.localStorage = localStorage.getItem("t") === "1"; } catch (e) { r.localStorage = String(e); }
r.libs = !!(window.marked && window.hljs && window.katex && window.JSZip && window.pdfjsLib && window.mammoth);
r.key = await (await fetch("/api/key")).json();
r.provider = await (await fetch("/api/provider")).json();
r.providerBadBase = (await fetch("/api/provider", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ key: "sk-x", base: "ftp://x" }) })).status === 400;
r.p2Settings = !!document.querySelector("#p2Field") && typeof loadProvider2 === "function";
r.models = (await (await fetch("/api/models")).json()).length;
r.chats = (await (await fetch("/api/chats")).json()).length;
r.imageModels = (await (await fetch("/api/models?type=image")).json()).length;
r.editModels = (await (await fetch("/api/models?type=inpaint")).json()).length;
const bad = await fetch("/api/image/generate", { method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" });
r.imageRoute = bad.status + " " + (await bad.text()).slice(0, 40);
r.modes = document.querySelectorAll("#modes button").length;
r.nativeTheme = !!window.webkit?.messageHandlers?.setTheme;
r.toolsFlag = (await (await fetch("/api/models")).json()).find(m => m.id === "deepseek-v4-1-flash-1017-uncensored")?.tools;
r.archiveTools = typeof archiveTool === "function" && typeof readZip === "function";
const b = window.webkit?.messageHandlers?.browser;
r.browserBridge = !!b;
if (b) {
  const opened = await b.postMessage({ cmd: "open", args: { url: "https://example.com" } });
  const snap = await b.postMessage({ cmd: "read" });
  r.browserOpen = opened.title + " | elements=" + snap.elementCount + " | " + (snap.elements || "").split("\n")[0];
  const shot = await b.postMessage({ cmd: "screenshot" });   // браузер скрыт — снимок всё равно должен получиться
  r.browserHiddenShot = shot.image ? "ok, " + Math.round(shot.image.length / 1024) + " КБ" : "FAIL " + shot.error;
  await b.postMessage({ cmd: "hide" });
}
const badKey = await fetch("/api/key", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ key: "not-a-real-key" }) });
r.badKeyRejected = badKey.status === 400 && (await (await fetch("/api/key")).json()).custom === false;
r.logo = (await fetch("/logo.svg")).status;
const gh = await fetch("/api/fetch", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ url: "https://raw.githubusercontent.com/octocat/Hello-World/master/README" }) });
r.fetchLink = gh.status + " " + (await gh.text()).trim();
r.fetchLocalBlocked = (await fetch("/api/fetch", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ url: "http://127.0.0.1:22" }) })).status;
r.title = document.title;
const usage = await (await fetch("/api/usage")).json();
r.usageRoute = Array.isArray(usage.events);
const pj = { id: "selftest_project", name: "t", files: [{ id: "f", name: "a.txt", kind: "text", data: "x" }], updated: 1 };
await fetch("/api/projects/" + pj.id, { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(pj) });
const listed = (await (await fetch("/api/projects")).json()).find(p => p.id === pj.id);
r.projectRoundtrip = listed?.fileCount === 1 && (await (await fetch("/api/projects/" + pj.id)).json()).files[0].data === "x";
await fetch("/api/projects/" + pj.id, { method: "DELETE" });
r.projectDeleted = !(await (await fetch("/api/projects")).json()).some(p => p.id === pj.id);
r.projectsUI = !!document.querySelector("#projectList") && !!document.querySelector("#chatProject");
r.nativeSave = !!window.webkit?.messageHandlers?.saveImage;
r.css = (await fetch("/app.css")).status;
const res = await fetch("/api/chat", { method: "POST", headers: { "Content-Type": "application/json" },
  body: JSON.stringify({ messages: [{ role: "user", content: "Reply with: OK" }], venice_parameters: { include_venice_system_prompt: false } }) });
r.chatStatus = res.status;
const reader = res.body.getReader(); const dec = new TextDecoder(); let text = "", chunks = 0;
for (;;) { const { value, done } = await reader.read(); if (done) break; chunks++; text += dec.decode(value); }
r.chunks = chunks;
r.reply = text.split("\n").filter(l => l.startsWith("data:") && !l.includes("[DONE]"))
  .map(l => { try { return JSON.parse(l.slice(5)).choices[0].delta.content || ""; } catch { return ""; } }).join("");
r.ui = !!document.querySelector("#composer") && !!document.querySelector("#chatList");
r.browserTool = agentEnabled() && !document.querySelector("#agentBtn") && !document.querySelector("#browserBtn");
const ac = new AbortController();
const long = await fetch("/api/chat", { method: "POST", signal: ac.signal, headers: { "Content-Type": "application/json" },
  body: JSON.stringify({ messages: [{ role: "user", content: "Write a 600-word story." }] }) });
const lr = long.body.getReader(); let got = 0;
setTimeout(() => ac.abort(), 2500);
try { for (;;) { const { done } = await lr.read(); if (done) break; got++; } r.aborted = false; } catch (e) { r.aborted = e.name; }
r.chunksBeforeStop = got;
r.aliveAfterStop = (await fetch("/api/key")).status === 200;
const bl = await (await fetch("/api/balance", { method: "POST" })).json();
r.balance = bl.balance ? "$" + bl.balance.usd : "нет данных";
const upd = await (await fetch("/api/update")).json();
r.update = upd.current + (upd.available ? " → " + upd.latest : " (новее нет" + (upd.error ? ": " + upd.error : "") + ")");
r.updateUI = typeof window.checkForUpdates === "function";
// Папка проекта: поиск, чтение, правка с откатом, команды, защита от выхода за папку
const fs = (op, body) => fetch("/api/fs/" + op, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ root: fsRoot, ...body }) }).then(x => x.json());
try {
  const info = await fs("info", {});
  r.fsInfo = info.files + " files, docs=" + (info.docs || []).map(d => d.name).join(",");
  r.fsList = (await fs("list", { pattern: "**/*.js" })).files.join(";");
  r.fsGrep = (await fs("grep", { query: "return 1" })).lines.join(";");
  r.fsRead = (await fs("read", { path: "src/app.js", offset: 2, limit: 1 })).text;
  const dry = await fs("edit", { path: "src/app.js", old: "return 1;", new: "return 2;", dry: true });
  const ed = await fs("edit", { path: "src/app.js", old: "return 1;", new: "return 2;" });
  const afterEdit = (await fs("read", { path: "src/app.js" })).text.includes("return 2;");
  await fs("undo", { backup: ed.backup });
  const afterUndo = (await fs("read", { path: "src/app.js" })).text.includes("return 1;");
  r.fsEditUndo = dry.line === 2 && afterEdit && afterUndo;
  r.fsAmbiguous = (await fs("edit", { path: "src/app.js", old: "n", new: "x" })).error?.slice(0, 30) || "НЕТ ОШИБКИ";
  const wr = await fs("write", { path: "new/file.txt", content: "hi" });
  r.fsWrite = wr.created === true && (await fs("read", { path: "new/file.txt" })).text === "1\thi";
  r.fsOutside = (await fs("read", { path: "../../../etc/hosts" })).error?.slice(0, 30) || "НЕТ ОШИБКИ";
  r.fsNotAllowed = (await fetch("/api/fs/read", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ root: "/etc", path: "hosts" }) }).then(x => x.json())).error?.slice(0, 30) || "НЕТ ОШИБКИ";
  const run = await fs("run", { command: "ls src && echo ok-$((2+2))" });
  r.fsRun = run.code + " " + run.output.trim().replace(/\n/g, " | ");
  const ac2 = new AbortController();
  const slow = fetch("/api/fs/run", { method: "POST", signal: ac2.signal, headers: { "Content-Type": "application/json" }, body: JSON.stringify({ root: fsRoot, command: "sleep 30" }) });
  setTimeout(() => ac2.abort(), 1000);
  const t0 = Date.now();
  try { await slow; } catch {}
  r.fsRunStop = Date.now() - t0 < 5000;
  r.fsMemory = (await fs("memory", { add: "тест" })).notes.includes("тест");
  r.fsUI = !document.querySelector("#folderBtn") && !document.querySelector("#webBtn") && !document.querySelector("#newProjectFolder") && typeof createProjectFromFolder === "function" && typeof fsTool === "function" && FS_TOOLS.length === 13 && WEB_TOOLS.length === 1 && typeof webSearch === "function" && typeof undoAll === "function" && S.streams instanceof Map && typeof streamOf === "function" && typeof workSummary === "function" && LEFT_RUNNING.test("npm run dev &") && !LEFT_RUNNING.test("a && b 2>&1") && INSTALL_RE.test("npx playwright install chromium") && !INSTALL_RE.test("npm install") && DANGER_RE.test("rm -rf site") && !DANGER_RE.test("rm a.png") && fileTargets("run_command", { command: "sed -n 1,50p index.html" })[0] === "index.html" && !document.querySelector("#agentBtn") && !!document.querySelector("#usageMini") && typeof playUpdateSound === "function" && typeof readVideo === "function" && VIDEO_EXT.test("Запись экрана.mov") && typeof streamRequest === "function" && typeof blindSafe === "function";
  // правка по устаревшей копии не проходит; после правки видно, как место выглядит теперь
  const rd = await fs("read", { path: "src/app.js" });
  const ok1 = await fs("edit", { path: "src/app.js", old: "return 1;", new: "return 22;", expect: rd.version });
  const stale = await fs("edit", { path: "src/app.js", old: "return 22;", new: "return 3;", expect: rd.version });
  const fresh = await fs("edit", { path: "src/app.js", old: "return 22;", new: "return 1;", expect: ok1.version });
  const exists = await fs("write", { path: "src/app.js", content: "x", mustBeNew: true });
  r.fsStale = !!rd.version && (ok1.snippet || "").includes("return 22;") && /изменился/.test(stale.error || "") && !fresh.error && /уже есть/.test(exists.error || "");
  r.fsSafeCmd = isSafeCommand("git status") && isSafeCommand("git diff --stat") && isSafeCommand("ls -la src") && !isSafeCommand("git push") && !isSafeCommand("ls; rm -rf x") && !isSafeCommand("git branch new-x") && !isSafeCommand("cat a > b");
  // папка проекта: все чаты проекта работают с ней
  S.projectCache.set("selftest-p", { id: "selftest-p", folder: { path: fsRoot, name: "t" } });
  r.fsProjectFolder = folderOf({ projectId: "selftest-p" })?.path === fsRoot && folderOf({ projectId: "nope" }) === null;
  S.projectCache.delete("selftest-p");
  // фоновая команда: сразу возвращается, потом видно завершение; долгую можно остановить
  const bg = await fs("run", { command: "echo bg-start; sleep 1; echo bg-end", background: true });
  const bgDone = await fs("job", { job: bg.job, wait: 10 });
  const bgLong = await fs("run", { command: "sleep 60", background: true });
  const bgStop = await fs("job", { job: bgLong.job, stop: true });
  r.fsJob = bg.running + "/" + bg.output.trim() + " → " + bgDone.running + "/" + bgDone.code + "/" + bgDone.output.trim() + "; stop=" + (bgStop.stopped && !bgStop.running);
  // «Откатить всё»: две правки подряд, откат с последней — файл как был
  const e1 = await fs("edit", { path: "src/app.js", old: "return 1;", new: "return 2;" });
  const e2 = await fs("edit", { path: "src/app.js", old: "return 2;", new: "return 3;" });
  const n1 = await fs("write", { path: "rollback-new.txt", content: "x" });
  for (const b of [n1.backup, e2.backup, e1.backup]) await fs("undo", { backup: b });
  r.fsRollback = (await fs("read", { path: "src/app.js" })).text.includes("return 1;") && !!(await fs("read", { path: "rollback-new.txt" })).error;
  const sym = await fs("symbols", {});
  r.fsSymbols = sym.files + " file(s): " + sym.map;
} catch (e) { r.fsError = String(e); }
// Правка архива: распаковка в рабочую копию, правка, сборка готового архива
try {
  const z = new JSZip();
  z.file("site/index.html", "<h1>Привет</h1>\n"); z.file("site/css/style.css", "h1{color:red}\n");
  z.file("site/run.sh", "echo hi\n", { unixPermissions: 0o100755 }); z.file("site/node_modules/x/i.js", "x");
  z.file("site/big.bin", new Uint8Array(5 * 1024 * 1024 + 7).fill(7));   // больше одной части записи — проверяет дозапись и большие тела запросов
  const blob = await z.generateAsync({ type: "blob", platform: "UNIX" });
  const zip = await JSZip.loadAsync(await blob.arrayBuffer(), { decodeFileName: AW.zipName });
  const plan = AW.planUnpack(zip);
  const made = await unpackArchive({ id: "selftest_work" }, { steps: [] }, { name: "site.zip" }, blob, plan, zip, { status: "run", text: "" });
  await fsApi("edit", { root: made.root, path: "index.html", old: "Привет", new: "Здравствуйте" });
  await fsApi("write", { root: made.root, path: "новый.js", content: "console.log(1)\n" });
  const { blob: out, report } = await packWork(made.base, made.root);
  const res = await JSZip.loadAsync(await out.arrayBuffer());
  r.workRoundtrip = plan.prefix === "site/" && plan.deps.join() === "node_modules" && report.changed.join() === "index.html" && report.added.join() === "новый.js" &&
    (await res.file("site/index.html").async("string")).includes("Здравствуйте") && !!res.file("site/node_modules/x/i.js") &&
    (res.file("site/run.sh").unixPermissions & 0o111) !== 0 && (await res.file("site/big.bin").async("uint8array")).length === 5 * 1024 * 1024 + 7;
  r.workIbm866 = AW.zipName(new Uint8Array([0x8f, 0xe0, 0xa8])) === "При";
  r.workRefuse = /рабочей копии/.test((await fs("put", { files: [{ path: "x.txt", data: "eA==" }] })).error || "");
  await fetch("/api/chats/selftest_work", { method: "DELETE" }); await new Promise(res => setTimeout(res, 500));
  r.workDropped = /Нет доступа|больше нет/.test((await fetch("/api/fs/files", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ root: made.root }) }).then(x => x.json())).error || "");
  r.workUI = typeof downloadArchive === "function" && typeof prepareWorkCopy === "function" && FS_TOOLS.length === 13 && typeof activeArchive === "function" &&
    !!document.querySelector('script[src="archive-work.js"]');
} catch (e) { r.workError = String(e); await fetch("/api/chats/selftest_work", { method: "DELETE" }).catch(() => {}); }
return JSON.stringify(r);
"""#
}
