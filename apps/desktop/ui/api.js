"use strict";
/*
 * Costura entre a interface e o backend (Api).
 *
 * Dentro do Tauri, cada chamada vira um `invoke` para um comando Rust do app
 * (ver src/commands.rs). Fora do Tauri (a pasta aberta num navegador comum),
 * as mesmas funções devolvem dados de demonstração iguais aos do protótipo.
 *
 * Contrato (JSON em camelCase, espelhando src/backend.rs):
 *   Settings    { nickname, fullName, sendShortcut: "enter"|"ctrl-enter", reduceMotion, model (chat), agentModel, engine, effort, agentWorkdir, claudeLoadUserConfig }
 *   ModelInfo   { id, name, description, agentCapable, role: "chat"|"agent"|"both" }
 *   ChatRequest { runId, mode: "chat"|"agent", conversationId, model (id), engine|null, effort, text, projectId|null (só na 1ª mensagem), history }
 *               (o backend monta o histórico pelo banco das conversas e ignora `history`; mande [])
 *   Conversas guardadas (conversas.db; só texto, nunca na memória pessoal):
 *   ConversationSummary { id, title, mode: "chat"|"agent", engine|null, model|null, projectId|null, createdAt, updatedAt (ms Unix) }
 *   ConversationDetail  { conversation: ConversationSummary, messages: [{ role: "user"|"assistant", content, createdAt }] }
 *   ChatEvent   { type: "queued", position } | { type: "started" } | { type: "delta", text } | { type: "reasoning", text }
 *             | { type: "usage", promptTokens, completionTokens } | { type: "notice", message }
 *             | { type: "tool", id, title|null, kind|null, status|null: "pending"|"running"|"complete"|"failed", detail|null }
 *             | { type: "permissionRequest", id, title, command, description, who }
 *             | { type: "memoryGrantRequest", id, scopes: ["profile"|"projects"|"memories"], reason }
 *             | { type: "done", reason: "completed"|"cancelled" } | { type: "error", message }
 *   ModeState   { holder: "free"|"chat"|"agent", chatAvailable, agentAvailable, reason|null, queuePosition|null, serverOnline, reloading: { model, tier, reason }|null }
 *   ModelInfo.profile (ver docs/CONTRATO-PERFIS.md): { fixed, tiers[{name,label,tokens,experimental,admissible}], autoCeiling, reasoningQualified, thinkingToggle, modes: { chat, agent: ModeProfile|null } }
 *   Prefs       { context: "auto"|tier|null, thinking: "on"|"off"|null, effort|null, temperature, topP, topK, minP, presencePenalty, repeatPenalty, maxTokens }  (null = padrão)
 *   ChatEvent também: { type: "context", tier, window, event: "none"|"cold"|"switch"|"grow"|"retry-grow" }
 *             | { type: "metrics", tokensPerSecond|null, contextTokens|null, window|null }  (motores de agente: o backend lê do edge)
 *   ServerView (painel do servidor; tamanhos em MiB/bytes/GiB como no monitor):
 *     { online, monitor (a máquina veio do monitor), phase: "idle"|"queued"|"loading"|"prompt"|"generating"|"busy"|"maintenance"|"offline",
 *       activeModel|null, loadedTier|null, publicModel|null, loadProgress (0–1)|null, queue: { active, queued, client|null },
 *       live: { model, tokensPerSecond|null, outputTokens, maxOutputTokens|null }|null,
 *       lastRequest: { model, tokensPerSecond|null, promptTokens|null, cachedTokens|null, outputTokens|null }|null,
 *       hardware: { gpuName, gpuUtil, vramTotalMiB, vramUsedMiB, vramSharedMiB, modelVramMiB, cpuName, cpuUtil,
 *                   ramTotalBytes, ramUsedBytes, commitLimitBytes, commitUsedBytes, gpuTempC, powerW, diskBytesPerSecond }|null (null sem o monitor),
 *       models: [{ id, name, active, starting, available, reason, loadedTier|null,
 *                  capacity: { requiredVramGiB, deviceVramGiB, reserveVramGiB, requiredPhysicalGiB, physicalHeadroomGiB, reservePhysicalGiB,
 *                              reclaimablePhysicalGiB, requiredCommitGiB, commitHeadroomGiB, reserveCommitGiB, reclaimableCommitGiB, reclaimable } }],
 *       advisories: [{ title, detail }],
 *       health: { environment: "canary"|"final"|null, ready, upstreamReady, capacityOk, capacityReason|null }|null (null desligado) }
 *   ServerAction (as ações da bandeja do servidor): { kind: "load"|"switch"|"unload", model } | { kind: "start"|"stop"|"claudeOfficial"|"claudeLocal" }
 *   ClaudeView (o Claude Desktop visto pela bandeja): { known (a bandeja respondeu), available, gatewayOk, detail|null }
 *   ServerDetail (página completa): { view: ServerView, snapshot: o JSON do monitor como veio (/api/snapshot)|null,
 *       status: o status do edge (sem o monitor)|null, inference: { live, recent }|null (sem o monitor),
 *       endpoints: { openai, anthropic, control, monitor } }
 *   Memória pessoal (só o app escreve; a auditoria só se lê):
 *   MemoryNote  { id, projectId|null, title, body, tags, createdAt, updatedAt }   MemoryDraft  { id|null, projectId|null, title, body, tags }
 *   ProjectNote { id, name, summary, updatedAt }                                   ProjectDraft { id|null, name, summary }
 *   ProfileFact { key, value }
 *   AuditItem   { id, at, subject, scope: "profile"|"projects"|"memories", action, query, resultIds: string[], decision }
 */
(function () {
  const core = window.__TAURI__ && window.__TAURI__.core;
  const inTauri = Boolean(core && typeof core.invoke === "function");

  const copy = value => JSON.parse(JSON.stringify(value));
  /* Perfis de demonstração, no formato do backend (docs/CONTRATO-PERFIS.md). */
  const tier = (name, label, tokens, extra) => ({ name, label, tokens, experimental: false, admissible: true, ...extra });
  const sampling = (t, topP, topK, minP, pres, rep) => ({ temperature: t, topP, topK, minP, presencePenalty: pres, repeatPenalty: rep });
  const demoModels = [
    { id: "qwen-3.8", name: "Qwen 3.8", description: "Modelo local pesado (27B)", agentCapable: true, role: "both",
      profile: { fixed: false, autoCeiling: "64k", reasoningQualified: true, thinkingToggle: true,
        tiers: [tier("32k", "32k", 32768), tier("64k", "64k", 65536), tier("128k", "128k", 131072, { admissible: false })],
        modes: {
          chat: { thinking: "on", effort: { default: "low", selectable: ["low"], experimental: ["medium", "xhigh"] },
            sampling: sampling(1.0, 0.95, 20, 0.0, 0.0, 1.0), samplingWhenThinkingOff: { temperature: 0.7 }, maxTokens: 8192 },
          agent: { thinking: "on", effort: { default: "medium", selectable: ["medium"], experimental: ["xhigh"] },
            sampling: sampling(1.0, 0.95, 20, 0.0, 0.0, 1.0), samplingWhenThinkingOff: { temperature: 0.7 }, maxTokens: 8192 } } } },
    { id: "gpt-oss-20b", name: "gpt-oss 20B", description: "Modelo local com raciocínio ajustável", agentCapable: true, role: "both",
      profile: { fixed: false, autoCeiling: "128k", reasoningQualified: true, thinkingToggle: false,
        tiers: [tier("32k", "32k", 32768), tier("128k", "128k", 131072)],
        modes: {
          chat: { thinking: "on", effort: { default: "medium", selectable: ["low", "medium", "high"], experimental: [] },
            sampling: sampling(1.0, 1.0, 0, 0.0, 0.0, 1.0), samplingWhenThinkingOff: {}, maxTokens: 8192 },
          agent: { thinking: "on", effort: { default: "medium", selectable: ["low", "medium", "high"], experimental: [] },
            sampling: sampling(1.0, 1.0, 0, 0.0, 0.0, 1.0), samplingWhenThinkingOff: {}, maxTokens: 16384 } } } },
    { id: "gemma-12b-qat", name: "Gemma 12B QAT", description: "Modelo local de contexto longo", agentCapable: true, role: "both",
      profile: { fixed: false, autoCeiling: "256k", reasoningQualified: true, thinkingToggle: true,
        tiers: [tier("32k", "32k", 32768), tier("256k", "256k", 262144), tier("1024k", "1M", 1048576, { experimental: true, admissible: false })],
        modes: {
          chat: { thinking: "on", effort: { default: "low", selectable: ["low", "medium", "high"], experimental: [] },
            sampling: sampling(1.0, 0.95, 64, 0.0, 0.0, 1.0), samplingWhenThinkingOff: {}, maxTokens: 8192 },
          agent: { thinking: "on", effort: { default: "medium", selectable: ["low", "medium", "high"], experimental: [] },
            sampling: sampling(1.0, 0.95, 64, 0.0, 0.0, 1.0), samplingWhenThinkingOff: {}, maxTokens: 8192 } } } }
  ];
  const profileLimits = {
    temperature: ["Temperatura", 0, 2], topP: ["Top P", 0.0001, 1], topK: ["Top K", 0, 200, true], minP: ["Min P", 0, 1],
    presencePenalty: ["Penalidade de presença", -2, 2], repeatPenalty: ["Penalidade de repetição", 0.5, 2], maxTokens: ["Saída máxima", 1, Infinity, true]
  };
  const emptyPrefs = () => ({ context: null, thinking: null, effort: null, temperature: null, topP: null, topK: null, minP: null,
    presencePenalty: null, repeatPenalty: null, maxTokens: null });
  const demoPrefs = {}; // só em RAM
  const demoPrefsFor = model => (demoPrefs[model] = demoPrefs[model] || { chat: emptyPrefs(), agent: emptyPrefs() });
  function demoPrefsSave(model, mode, prefs) {
    const found = demoModels.find(m => m.id === model);
    if (!found) return Promise.reject("Este modelo não existe.");
    const card = found.profile.modes[mode];
    if (!card) return Promise.reject("Este modelo não tem o modo " + (mode === "agent" ? "agente" : "chat") + ".");
    const clean = { ...emptyPrefs(), ...prefs }, warnings = [];
    for (const [key, [label, min, max, integer]] of Object.entries(profileLimits)) {
      const value = clean[key];
      if (value == null) continue;
      const maxTokens = key === "maxTokens" ? Math.min(max, found.profile.tiers[found.profile.tiers.length - 1].tokens) : max;
      if (!Number.isFinite(value) || value < min || value > maxTokens || (integer && !Number.isInteger(value))) {
        warnings.push(label + " fora da faixa" + (Number.isFinite(maxTokens) ? " (" + min + " a " + maxTokens + ")" : " (mínimo " + min + ")") + ": o padrão será usado.");
        clean[key] = null;
      }
    }
    if (clean.context && clean.context !== "auto" && !found.profile.tiers.some(t => t.name === clean.context)) { warnings.push("Contexto desconhecido: o automático será usado."); clean.context = null; }
    const allowedEffort = [...card.effort.selectable, ...card.effort.experimental];
    if (clean.effort && !allowedEffort.includes(clean.effort)) { warnings.push("Esforço indisponível neste modo: o padrão será usado."); clean.effort = null; }
    demoPrefsFor(model)[mode] = clean;
    return Promise.resolve({ prefs: copy(demoPrefsFor(model)), warnings });
  }
  const demoDefaults = {
    nickname: "Usuário", fullName: "", sendShortcut: "enter", reduceMotion: false,
    model: "qwen-3.8", agentModel: "qwen-3.8", engine: "opencode", effort: "medium", experimentalEffort: false, agentWorkdir: "", claudeLoadUserConfig: true
  };
  const demoChatAnswer = "Esta é uma resposta de demonstração, enviada em pedaços como o servidor local faria. Na aplicação, o modelo escolhido responde aqui, com a mesma tipografia e os controles desta conversa.";
  const demoAgentAnswer = "Vou conferir a organização do projeto e validar os testes. Antes de executar um comando, peço a sua permissão.";
  const demoCancelled = new Set();
  const demoLoaded = {};
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));

  /* ---- Servidor de demonstração: a máquina do dono, com números plausíveis ---- */
  const demoCaps = { // GiB: VRAM pedida, RAM física pedida (com a reserva), commit pedido (com a reserva)
    "qwen-3.8": { vram: 11.4, ram: 11.9, commit: 25.4 },
    "gpt-oss-20b": { vram: 11.1, ram: 9.8, commit: 22.0 },
    "gemma-12b-qat": { vram: 9.7, ram: 8.6, commit: 26.9 },
    "qwen-3.6-35b": { vram: 12.5, ram: 18.2, commit: 32.6 }
  };
  const demoServerModels = [...demoModels.map(m => [m.id, m.name]), ["qwen-3.6-35b", "Qwen 3.6 35B-A3B"]];
  let demoActive = null, demoLive = null, demoLast = null;
  let demoOnline = true, demoBootUntil = 0; // as ações do painel desligam e religam o servidor de mentira
  function demoServerSnapshot() {
    const wobble = (value, spread) => value + (Math.random() - 0.5) * spread;
    const held = demoActive ? demoCaps[demoActive] : null;
    const heldRam = held ? held.ram - 2.0 : 0, heldCommit = held ? held.commit - 4.0 : 0, heldVram = held ? held.vram - 1.0 : 0;
    const ramTotal = 31.1, commitLimit = 63.1;
    const ramUsed = wobble(13.6, 0.3) + heldRam, commitUsed = wobble(24.1, 0.3) + heldCommit;
    const generating = demoLive && !demoLive.loading;
    const models = demoServerModels.map(([id, name]) => {
      const cap = demoCaps[id], active = id === demoActive;
      const reclaimRam = held && !active ? heldRam : 0, reclaimCommit = held && !active ? heldCommit : 0;
      const physicalHeadroom = ramTotal - ramUsed + reclaimRam, commitHeadroom = commitLimit - commitUsed + reclaimCommit;
      const fitsRam = physicalHeadroom >= cap.ram, fitsCommit = commitHeadroom >= cap.commit;
      return {
        id, name, active, starting: Boolean(demoLive && demoLive.loading && demoLive.model === id),
        available: active || (fitsRam && fitsCommit),
        reason: active ? "model_already_running" : !fitsRam ? "insufficient_physical_memory" : !fitsCommit ? "insufficient_commit_headroom" : "commit_headroom_available",
        loadedTier: active ? demoLoaded[id] || null : null,
        capacity: { requiredVramGiB: cap.vram, deviceVramGiB: 15.9, reserveVramGiB: 1.0,
          requiredPhysicalGiB: cap.ram, physicalHeadroomGiB: physicalHeadroom, reservePhysicalGiB: 2.0, reclaimablePhysicalGiB: reclaimRam || null,
          requiredCommitGiB: cap.commit, commitHeadroomGiB: commitHeadroom, reserveCommitGiB: 4.0, reclaimableCommitGiB: reclaimCommit || null,
          reclaimable: Boolean(reclaimRam) }
      };
    });
    const live = demoLive && !demoLive.loading ? {
      model: demoLive.model, outputTokens: demoLive.pieces, maxOutputTokens: 8192,
      tokensPerSecond: demoLive.firstAt && performance.now() - demoLive.firstAt > 300 ? demoLive.pieces / ((performance.now() - demoLive.firstAt) / 1000) : null
    } : null;
    const view = {
      online: true, monitor: true,
      phase: !demoLive ? "idle" : demoLive.loading ? "loading" : demoLive.firstAt ? "generating" : "prompt",
      activeModel: demoActive, loadedTier: demoActive ? demoLoaded[demoActive] || null : null, publicModel: "gemma-12b-qat",
      loadProgress: demoLive && demoLive.loading ? Math.min(0.97, (performance.now() - demoLive.startedAt) / (demoLive.duration || 1400)) : null,
      queue: { active: demoLive ? 1 : 0, queued: 0, client: demoLive ? (demoLive.loading && demoLive.duration ? "painel" : "ia-sh-2") : null },
      live, lastRequest: demoLast,
      hardware: {
        gpuName: "AMD Radeon RX 9070 XT", gpuUtil: Math.max(0, wobble(generating ? 95 : 5, 6)),
        vramTotalMiB: 16304, vramUsedMiB: (wobble(3.4, 0.1) + heldVram) * 1024, vramSharedMiB: wobble(0.6, 0.05) * 1024,
        modelVramMiB: held ? heldVram * 1024 : null,
        cpuName: "AMD Ryzen 7 7700X · 8 núcleos, 16 threads", cpuUtil: Math.max(0, wobble(generating ? 14 : 6, 4)),
        ramTotalBytes: ramTotal * 1024 ** 3, ramUsedBytes: ramUsed * 1024 ** 3,
        commitLimitBytes: commitLimit * 1024 ** 3, commitUsedBytes: commitUsed * 1024 ** 3,
        gpuTempC: wobble(generating ? 71 : 52, 2), powerW: wobble(generating ? 236 : 34, 8), diskBytesPerSecond: Math.max(0, wobble(180000, 120000))
      },
      models,
      advisories: [{ title: "Gravação de tela usando a GPU", detail: "Um programa está no motor de vídeo da placa (Instant Replay). Ele divide a GPU com o modelo." }],
      health: { environment: "canary", ready: true, upstreamReady: true, capacityOk: true, capacityReason: null }
    };
    // desligado (ou subindo): o monitor ainda mede a máquina, mas o edge não responde
    if (!demoOnline || performance.now() < demoBootUntil) {
      return { ...view, online: false, phase: "offline", activeModel: null, loadedTier: null, publicModel: null, loadProgress: null,
        queue: { active: 0, queued: 0, client: null }, live: null, lastRequest: null, models: [], advisories: [], health: null };
    }
    return view;
  }

  /* As ações do painel do servidor, de mentira: carregar demora, e o que não cabe é recusado como o edge recusaria. */
  async function demoServerAction(action) {
    const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
    const offline = () => !demoOnline || performance.now() < demoBootUntil;
    switch (action && action.kind) {
      case "load": case "switch": {
        if (offline()) throw "O servidor local não está disponível.";
        if (demoLive) throw "Há uma inferência ativa ou na fila. Tente de novo quando a fila esvaziar.";
        const model = demoServerSnapshot().models.find(m => m.id === action.model);
        if (!model) throw "O modelo não está autorizado neste ambiente.";
        if (!model.available) throw "O modelo não cabe com as margens de segurança atuais.";
        demoActive = null;
        demoLive = { model: action.model, loading: true, startedAt: performance.now(), duration: 3200, firstAt: null, pieces: 0 };
        await sleep(3200);
        const known = demoModels.find(m => m.id === action.model);
        if (!demoLoaded[action.model] && known && known.profile) demoLoaded[action.model] = known.profile.autoCeiling || known.profile.tiers[0].name;
        demoActive = action.model; demoLive = null;
        return;
      }
      case "unload":
        if (offline()) throw "O servidor local não está disponível.";
        await sleep(700); demoActive = null; return;
      case "stop": await sleep(900); demoOnline = false; demoActive = null; demoLive = null; return;
      case "start": await sleep(500); demoOnline = true; demoBootUntil = performance.now() + 2500; return;
      case "claudeOfficial": case "claudeLocal": await sleep(800); return;
      default: throw "Ação do servidor desconhecida.";
    }
  }

  /* Snapshot de monitor de demonstração para a página completa, coerente com demoServerSnapshot. */
  const demoProfiles = {
    "qwen-3.8": { display: "Qwen 3.8 27B | UD-Q3_K_XL | 128k context", weights: "Qwen3.8-27B-UD-Q3_K_XL", ctx: 131072, out: 8192, kv: "q4_0", reasoning: 6144, compact: 114688,
      caps: { chat_completions: true, streaming: true, function_calling: true, reasoning: true, structured_output: false, responses: false } },
    "gpt-oss-20b": { display: "gpt-oss 20B | MXFP4 | 128k context", weights: "gpt-oss-20b-MXFP4", ctx: 131072, out: 16384, kv: "q8_0", reasoning: null, compact: 114688,
      caps: { chat_completions: true, streaming: true, function_calling: false, reasoning: false, structured_output: false, responses: false } },
    "gemma-12b-qat": { display: "Gemma 4 12B QAT | UD-Q4_K_XL | 256k context", weights: "gemma-4-12b-it-qat-UD-Q4_K_XL", ctx: 262144, out: 20480, kv: "q4_0", reasoning: 6144, compact: 229376,
      caps: { chat_completions: true, streaming: true, function_calling: false, reasoning: true, structured_output: false, responses: false } },
    "qwen-3.6-35b": { display: "Qwen 3.6 35B-A3B | UD-Q2_K_XL | 256k context", weights: "Qwen3.6-35B-A3B-UD-Q2_K_XL", ctx: 262144, out: 32768, kv: "q4_0", reasoning: 6144, compact: 221184, moe: 8,
      caps: { chat_completions: true, streaming: true, function_calling: false, reasoning: true, structured_output: false, responses: false } }
  };
  const demoRequests = [];
  const demoTimeline = [
    { at: new Date(Date.now() - 3600000).toISOString(), code: "monitor_started", severity: "info" },
    { at: new Date(Date.now() - 3500000).toISOString(), code: "edge_up", severity: "ok" },
    { at: new Date(Date.now() - 1800000).toISOString(), code: "advisory_raised", severity: "warn", detail: "gpu_video_engine", source: "obs64.exe" }
  ];
  const demoHistory = { tokens_per_second: [], gpu_util: [], vram_dedicated_mib: [], cpu_util: [], ram_used_bytes: [], commit_used_bytes: [], power_w: [], gpu_temp_c: [], disk_bytes_per_second: [], vram_shared_mib: [] };
  function demoMonitorRaw(view) {
    const hw = view.hardware, live = view.live;
    const push = (key, value) => { const list = demoHistory[key]; list.push(value); if (list.length > 90) list.shift(); };
    push("tokens_per_second", live && live.tokensPerSecond != null ? live.tokensPerSecond : null);
    push("gpu_util", hw.gpuUtil); push("vram_dedicated_mib", hw.vramUsedMiB); push("cpu_util", hw.cpuUtil);
    push("ram_used_bytes", hw.ramUsedBytes); push("commit_used_bytes", hw.commitUsedBytes); push("power_w", hw.powerW);
    push("gpu_temp_c", hw.gpuTempC); push("disk_bytes_per_second", hw.diskBytesPerSecond); push("vram_shared_mib", hw.vramSharedMiB);
    const modelStatuses = view.models.map(m => {
      const p = demoProfiles[m.id];
      return { id: m.id, available: m.available, active: m.active, process_state: m.starting ? "starting" : m.active ? "running" : "stopped",
        reason: m.reason, loaded_tier: m.loadedTier, context_tokens: p.ctx,
        capacity: { required_vram_gib: m.capacity.requiredVramGiB, device_vram_gib: 15.9, required_physical_gib: m.capacity.requiredPhysicalGiB,
          physical_headroom_gib: m.capacity.physicalHeadroomGiB, required_commit_gib: m.capacity.requiredCommitGiB,
          commit_headroom_gib: m.capacity.commitHeadroomGiB, measured: m.id !== "qwen-3.6-35b" },
        runtime: { id: "amd-rocm-qwen38", engine: "llama.cpp", variant: "upstream", backend: "ROCm", commit: "b10549", checkpoint_capable: false },
        profile: { weights: p.weights, cache_type_k: p.kv, cache_type_v: p.kv, max_output_tokens: p.out, n_predict: p.out,
          reasoning_budget: p.reasoning, compact_threshold_tokens: p.compact, moe_offload: p.moe ? { cpu_moe_layers: p.moe } : undefined },
        checkpoints: { configured: true, ctx_checkpoints: 32, runtime_capable: false } };
    });
    return {
      edge: { reachable: true, status: {
        version: "2.0.0-canary.1", ready: true, active_model: view.activeModel || "",
        gate: { active: view.queue.active, queued: view.queue.queued, active_client: view.queue.client },
        capacity: { model: view.publicModel, device_vram_gib: 15.9 },
        models: view.models.map(m => ({ id: m.id, display_name: demoProfiles[m.id].display, capabilities: demoProfiles[m.id].caps })),
        model_statuses: modelStatuses,
        runtimes: [
          { id: "amd-rocm-qwen38", engine: "llama.cpp", variant: "upstream", backend: "ROCm", commit: "b10549", checkpoint_capable: false },
          { id: "unsloth-runtime-candidate", engine: "llama.cpp", variant: "unsloth", backend: "ROCm", commit: "b10225", checkpoint_capable: false }
        ],
        deployment: { environment: "canary", release: "rel/canary-eigent-models-20261127", version: "2.0.0-canary.1", commit: "dfa7668",
          source_dirty: false, status: "active", created_utc: "2026-11-27T16:53:00Z" }
      } },
      activity: { phase: view.phase === "idle" ? (view.activeModel ? "ready" : "idle") : view.phase },
      machine: { cpu_name: "AMD Ryzen 7 7700X", cores: 8, threads: 16 },
      hardware: {
        gpu_processes: [
          { pid: 4120, name: "llama-server.exe", tool: "IA Local", vram_dedicated_mib: hw.modelVramMiB || 0, gpu_util: hw.gpuUtil },
          { pid: 7712, name: "dwm.exe", vram_dedicated_mib: 1450, gpu_util: 3 },
          { pid: 9020, name: "obs64.exe", vram_dedicated_mib: 700, gpu_util: 2, video_util: 18 },
          { pid: 6604, name: "msedgewebview2.exe", vram_dedicated_mib: 380, gpu_util: 1 }
        ],
        memory_consumers: [
          { name: "llama-server.exe", count: 1, working_set_bytes: 6.5 * 1024 ** 3, private_bytes: 6.9 * 1024 ** 3 },
          { name: "chrome.exe", count: 31, working_set_bytes: 4.1 * 1024 ** 3, private_bytes: 3.6 * 1024 ** 3 },
          { name: "Code.exe", count: 14, working_set_bytes: 2.2 * 1024 ** 3, private_bytes: 1.9 * 1024 ** 3 },
          { name: "msedgewebview2.exe", count: 7, working_set_bytes: 0.39 * 1024 ** 3, private_bytes: 0.27 * 1024 ** 3 }
        ]
      },
      sources: [
        { id: "lmstudio-1234", kind: "lmstudio", label: "LM Studio", process: "LM Studio.exe", status: "running", activity: "idle", endpoint: "http://127.0.0.1:1234",
          models: [], library: [{ id: "qwen2.5-coder-7b-instruct", params: "7B", quantization: "Q4_K_M", context_max: 32768, size_bytes: 4.7e9 }] }
      ],
      requests: demoRequests.slice(-64).reverse(),
      timeline: demoTimeline.slice(-50).reverse(),
      history: demoHistory,
      advisories: []
    };
  }
  async function demoServerDetail() {
    const view = demoServerSnapshot();
    return { view, snapshot: demoMonitorRaw(view), status: null, inference: null,
      endpoints: { openai: "http://127.0.0.1:18090/v1", anthropic: "http://127.0.0.1:18090", control: "http://127.0.0.1:18091", monitor: "http://127.0.0.1:18095" } };
  }

  function newRunId() {
    return (crypto.randomUUID && crypto.randomUUID()) || "run-" + Date.now() + "-" + Math.random().toString(16).slice(2);
  }
  function storage() { try { return window.localStorage; } catch { return null; } }

  async function demoSettingsGet() {
    const store = storage();
    try { return { ...demoDefaults, ...JSON.parse((store && store.getItem("ia_sh_2.settings")) || "{}") }; }
    catch { return { ...demoDefaults }; }
  }
  async function demoSettingsSave(settings) {
    const store = storage();
    try { if (store) store.setItem("ia_sh_2.settings", JSON.stringify(settings)); } catch { /* sem armazenamento */ }
    return settings;
  }
  /* ---- Conversas de demonstração (só em RAM; a prévia no navegador não grava nada) ---- */
  const titleLimit = 100;
  function titleFromText(text) {
    const flat = String(text).split(/\s+/).map(word => word.replace(/[\u0000-\u001f\u007f-\u009f]/g, "")).filter(Boolean).join(" ");
    if (!flat) return "Nova conversa";
    const chars = [...flat];
    return chars.length <= 60 ? flat : chars.slice(0, 60).join("").trimEnd() + "…";
  }
  const hoursAgo = n => Date.now() - n * 3600000;
  const demoConversations = [
    { id: "demo-interface", title: "Pensar a interface do projeto", mode: "chat", engine: null, model: "qwen-3.8", projectId: 1, createdAt: hoursAgo(1), updatedAt: hoursAgo(1),
      messages: [
        { role: "user", content: "Como podemos deixar a interface do projeto mais tranquila de usar?" },
        { role: "assistant", content: "Podemos trazer a atmosfera do Ahri para este espaço e manter a conversa no centro da experiência." }] },
    { id: "demo-referencias", title: "Organizar minhas referências", mode: "chat", engine: null, model: "qwen-3.8", projectId: null, createdAt: hoursAgo(2), updatedAt: hoursAgo(2),
      messages: [
        { role: "user", content: "Me ajude a organizar minhas referências." },
        { role: "assistant", content: "Podemos reunir suas referências por assunto e registrar a ideia central de cada uma." }] },
    { id: "demo-motores", title: "Comparar os motores de agente", mode: "agent", engine: "opencode", model: "qwen-3.8", projectId: null, createdAt: hoursAgo(3), updatedAt: hoursAgo(3),
      messages: [
        { role: "user", content: "Compare os motores de agente deste projeto." },
        { role: "assistant", content: "Vou conferir a organização do projeto e comparar a clareza das propostas e o controle sobre as ações." }] }
  ];
  const summaryOf = ({ messages, ...summary }) => ({ ...summary });
  function demoRecord(req, role, content) {
    let conversation = demoConversations.find(c => c.id === req.conversationId);
    if (!conversation) {
      const now = Date.now();
      conversation = { id: req.conversationId, title: titleFromText(content), mode: req.mode, engine: req.engine || null,
        model: req.model || null, projectId: req.projectId == null ? null : Number(req.projectId), createdAt: now, updatedAt: now, messages: [] };
      demoConversations.unshift(conversation);
    }
    conversation.messages.push({ role, content, createdAt: Date.now() });
    conversation.updatedAt = Date.now();
    demoConversations.sort((a, b) => b.updatedAt - a.updatedAt);
  }
  async function demoChatSend(req, onEvent) {
    const agent = req.mode === "agent";
    demoRecord(req, "user", req.text);
    onEvent({ type: "started" });
    const history = demoConversations.find(c => c.id === req.conversationId);
    const prompt = 900 + Math.round((history ? history.messages.reduce((sum, m) => sum + m.content.length, 0) : 0) / 3.6);
    demoLive = { model: req.model, startedAt: performance.now(), loading: false, firstAt: null, pieces: 0, prompt };
    const found = demoModels.find(m => m.id === req.model);
    if (found) {
      const wanted = demoPrefsFor(found.id)[agent ? "agent" : "chat"].context;
      const tierName = wanted && wanted !== "auto" ? wanted : found.profile.autoCeiling;
      const first = !demoLoaded[found.id] || demoActive !== found.id;
      const grow = !first && demoLoaded[found.id] !== tierName && wanted && wanted !== "auto";
      const info = found.profile.tiers.find(t => t.name === (grow || first ? tierName : demoLoaded[found.id])) || found.profile.tiers[0];
      demoLoaded[found.id] = info.name;
      onEvent({ type: "context", tier: info.name, window: info.tokens, event: first ? "cold" : grow ? "grow" : "none" });
      if (first || grow) {
        demoLive.loading = true;
        demoTimeline.push({ at: new Date().toISOString(), code: "model_loading", severity: "info", model: found.id, detail: "request" });
        await sleep(1400); demoLive.loading = false;
        demoTimeline.push({ at: new Date().toISOString(), code: "model_loaded", severity: "ok", model: found.id, detail: "request", value: 1400 });
      }
      demoActive = found.id;
    }
    const words = (agent ? demoAgentAnswer : demoChatAnswer).split(" ");
    let reply = "";
    const finish = () => {
      const completion = Math.round(demoLive.pieces * 1.3);
      // velocidade nominal do servidor falso (1,3 token a cada 35 ms): não depende do navegador
      // atrasar os timers quando a página está em segundo plano
      const nominal = 1.3 / 0.035;
      onEvent({ type: "usage", promptTokens: prompt, completionTokens: completion });
      onEvent({ type: "metrics", tokensPerSecond: nominal });
      demoLast = { model: req.model, promptTokens: prompt, cachedTokens: Math.max(0, prompt - 400), outputTokens: completion,
        tokensPerSecond: nominal };
      demoRequests.push({ source_id: "edge", source_label: "IA Local", via: "edge", started_at: new Date(Date.now() - words.length * 35).toISOString(),
        duration_ms: Math.round(words.length * 35 + 180), model: req.model, route: "chat", status: 200,
        prompt_tokens: prompt, cached_tokens: demoLast.cachedTokens, output_tokens: completion,
        prompt_tokens_per_second: 1450, decode_tokens_per_second: nominal, ttft_ms: 180 });
      demoLive = null;
    };
    for (const word of words) {
      if (demoCancelled.delete(req.runId)) {
        if (reply.trim()) demoRecord(req, "assistant", reply.trim());
        finish();
        onEvent({ type: "done", reason: "cancelled" }); return;
      }
      await sleep(35);
      reply += word + " ";
      if (!demoLive.firstAt) demoLive.firstAt = performance.now();
      demoLive.pieces += 1;
      onEvent({ type: "delta", text: word + " " });
    }
    demoRecord(req, "assistant", reply.trim());
    finish();
    if (agent) {
      onEvent({ type: "permissionRequest", id: "demo-permission", title: "Posso executar este comando?",
        command: "cargo test --workspace", description: "Executa os testes do projeto. O resultado aparece nesta conversa.",
        who: "Agente · no projeto IA_SH_2" });
    } else if (/mem[óo]ria/i.test(req.text)) {
      onEvent({ type: "memoryGrantRequest", id: "demo-memory", scopes: ["profile", "projects"],
        reason: "O modelo pediu contexto sobre você para responder melhor." });
    }
    onEvent({ type: "done", reason: "completed" });
  }

  /* ---- Memória de demonstração (só em RAM; some ao recarregar a página) ---- */
  const memoryLimits = { title: 200, body: 8000, tags: 200, name: 120, summary: 1000, key: 64, value: 2000 };
  const demoStamp = "2026-11-28T12:00:00.000Z";
  const demoMemory = {
    nextId: 4,
    profile: [
      { key: "cidade", value: "Recife" },
      { key: "idioma", value: "Português do Brasil" },
      { key: "trabalho", value: "Escreve software no tempo livre" }
    ],
    projects: [
      { id: 2, name: "Horta em casa", summary: "Canteiros na varanda, com ervas e temperos.", updatedAt: demoStamp },
      { id: 1, name: "IA_SH_2", summary: "App desktop para conversar com modelos locais e agentes.", updatedAt: demoStamp }
    ],
    memories: [
      { id: 3, projectId: 1, title: "Decisão sobre a interface", body: "A interface segue o visual Ahri: vidro e tons neutros.", tags: "interface decisão", createdAt: demoStamp, updatedAt: demoStamp },
      { id: 2, projectId: 2, title: "Mudas para comprar", body: "Manjericão, hortelã e cebolinha.", tags: "horta lista", createdAt: demoStamp, updatedAt: demoStamp },
      { id: 1, projectId: null, title: "Receita de bolo", body: "Bolo de limão com raspas e farinha integral.", tags: "cozinha", createdAt: demoStamp, updatedAt: demoStamp }
    ],
    audit: [
      { id: 4, at: "2026-11-28T14:21:09.000Z", subject: "opencode/qwen-3.8", scope: "profile", action: "perfil_ler", query: "", resultIds: ["cidade", "idioma"], decision: "allow_once" },
      { id: 3, at: "2026-11-28T14:20:41.000Z", subject: "opencode/qwen-3.8", scope: "projects", action: "projetos_listar", query: "", resultIds: [], decision: "deny" },
      { id: 2, at: "2026-11-28T14:02:17.000Z", subject: "opencode/qwen-3.8", scope: "memories", action: "memoria_buscar", query: "bolo", resultIds: ["1"], decision: "allow_session" },
      { id: 1, at: "2026-11-28T14:01:50.000Z", subject: "opencode/qwen-3.8", scope: "memories", action: "memoria_buscar", query: "interface", resultIds: [], decision: "deny_timeout" }
    ]
  };
  const memoryFail = message => Promise.reject(message);
  /** Mesma regra do backend: sem espaços nas pontas, sem controle, no limite de caracteres. */
  function cleanText(label, text, max, { multiline = false, required = false } = {}) {
    const value = String(text == null ? "" : text).trim();
    const control = multiline ? /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f]/ : /[\u0000-\u001f\u007f-\u009f]/;
    if (control.test(value)) throw `${label} tem caracteres que não podem ser gravados.`;
    if (required && !value) throw `Preencha ${label.toLowerCase()}.`;
    if ([...value].length > max) throw `${label} passa do limite de ${max} caracteres (${[...value].length}).`;
    return value;
  }
  const gone = what => `${what} não existe mais.`;
  function demoMemoryOp(work) {
    try { return Promise.resolve(work()); } catch (error) { return memoryFail(typeof error === "string" ? error : "Não foi possível gravar.") }
  }
  const demoMemorySave = draft => demoMemoryOp(() => {
    const title = cleanText("O título", draft.title, memoryLimits.title, { required: true });
    const body = cleanText("O texto", draft.body, memoryLimits.body, { multiline: true });
    const tags = cleanText("As etiquetas", draft.tags, memoryLimits.tags, { multiline: true }).split(/\s+/).filter(Boolean).join(" ");
    const projectId = draft.projectId == null ? null : Number(draft.projectId);
    if (projectId !== null && !demoMemory.projects.some(p => p.id === projectId)) throw gone("Este projeto");
    const now = new Date().toISOString();
    let note;
    if (draft.id != null) {
      const at = demoMemory.memories.findIndex(m => m.id === draft.id);
      if (at < 0) throw gone("Esta memória");
      [note] = demoMemory.memories.splice(at, 1);
      Object.assign(note, { projectId, title, body, tags, updatedAt: now });
    } else {
      note = { id: demoMemory.nextId++, projectId, title, body, tags, createdAt: now, updatedAt: now };
    }
    demoMemory.memories.unshift(note);
    return copy(note);
  });
  const demoProjectSave = draft => demoMemoryOp(() => {
    const name = cleanText("O nome", draft.name, memoryLimits.name, { required: true });
    const summary = cleanText("O resumo", draft.summary, memoryLimits.summary, { multiline: true });
    const now = new Date().toISOString();
    let project;
    if (draft.id != null) {
      const at = demoMemory.projects.findIndex(p => p.id === draft.id);
      if (at < 0) throw gone("Este projeto");
      [project] = demoMemory.projects.splice(at, 1);
      Object.assign(project, { name, summary, updatedAt: now });
    } else {
      project = { id: demoMemory.nextId++, name, summary, updatedAt: now };
    }
    demoMemory.projects.unshift(project);
    return copy(project);
  });
  const demoProfileSet = fact => demoMemoryOp(() => {
    const key = cleanText("A chave", fact.key, memoryLimits.key, { required: true });
    const value = cleanText("O valor", fact.value, memoryLimits.value, { multiline: true, required: true });
    const known = demoMemory.profile.find(f => f.key === key);
    if (known) known.value = value; else demoMemory.profile.push({ key, value });
    return { key, value };
  });

  const call = (name, args) => core.invoke(name, args);

  window.Api = {
    inTauri,
    newRunId,
    /** Lê as configurações salvas. */
    settingsGet: () => inTauri ? call("settings_get") : demoSettingsGet(),
    /** Salva as configurações completas e devolve o que foi gravado. */
    settingsSave: settings => inTauri ? call("settings_save", { settings }) : demoSettingsSave(settings),
    /** Abre o seletor nativo de pasta; devolve o caminho ou null se cancelou. Fora do Tauri, devolve uma pasta de exemplo. */
    workdirPick: async () => inTauri ? call("workdir_pick") : "C:\\Users\\você\\projeto-demo",
    /** Lista os modelos disponíveis. */
    modelsList: async () => inTauri ? call("models_list") : copy(demoModels),
    /** Preferências do modelo nos dois modos: { chat: Prefs, agent: Prefs } (null = padrão). */
    modelPrefsGet: async model => inTauri ? call("model_prefs_get", { model }) : copy(demoPrefsFor(model)),
    /** Salva as preferências de um modo; devolve { prefs: {chat, agent}, warnings: [texto] }. */
    modelPrefsSave: (model, mode, prefs) => inTauri ? call("model_prefs_save", { model, mode, prefs }) : demoPrefsSave(model, mode, prefs),
    /** Volta um modo aos padrões do cartão; mesmo formato do salvar. */
    modelPrefsReset: (model, mode) => inTauri ? call("model_prefs_reset", { model, mode })
      : demoPrefsSave(model, mode, emptyPrefs()),
    /**
     * Envia uma mensagem (chat ou agente). `onEvent` recebe cada ChatEvent;
     * a promessa resolve quando o stream termina.
     */
    chatSend(req, onEvent) {
      if (!inTauri) return demoChatSend(req, onEvent);
      const channel = new core.Channel();
      channel.onmessage = onEvent;
      return call("chat_send", { req, onEvent: channel });
    },
    /** Interrompe uma resposta em andamento. */
    chatCancel(runId) {
      if (!inTauri) { demoCancelled.add(runId); return Promise.resolve(); }
      return call("chat_cancel", { runId });
    },
    /** Identificador de uma conversa nova (a interface o gera; o backend cria a conversa no primeiro envio). */
    newConversationId: () => (crypto.randomUUID && crypto.randomUUID()) || "conv-" + Date.now() + "-" + Math.random().toString(16).slice(2),
    /** As conversas guardadas, da mais recente para a mais antiga (até `limit`, padrão 50); com `projectId`, só as do projeto. */
    conversationList: async (limit, projectId) => inTauri ? call("conversation_list", { limit: limit || null, projectId: projectId == null ? null : projectId })
      : demoConversations.filter(c => projectId == null || c.projectId === projectId).slice(0, limit || 50).map(summaryOf),
    /** Põe a conversa num projeto (ou a tira, com null) e devolve como ficou. */
    conversationMove: async (id, projectId) => {
      if (inTauri) return call("conversation_move", { id, projectId: projectId == null ? null : projectId });
      const found = demoConversations.find(c => c.id === id);
      if (!found) throw "Esta conversa não existe mais.";
      if (projectId != null && !demoMemory.projects.some(p => p.id === projectId)) throw "Este projeto não existe mais.";
      found.projectId = projectId == null ? null : projectId;
      return summaryOf(found);
    },
    /** Uma conversa com as mensagens. Rejeita se ela não existe. */
    conversationGet: async id => {
      if (inTauri) return call("conversation_get", { id });
      const found = demoConversations.find(c => c.id === id);
      if (!found) throw "Esta conversa não existe mais.";
      return copy({ conversation: summaryOf(found), messages: found.messages });
    },
    /** Troca o título e devolve como ficou. */
    conversationRename: async (id, title) => {
      if (inTauri) return call("conversation_rename", { id, title });
      const found = demoConversations.find(c => c.id === id);
      const clean = String(title).trim();
      if (!found) throw "Esta conversa não existe mais.";
      if (!clean) throw "Preencha o título.";
      if ([...clean].length > titleLimit) throw `O título passa do limite de ${titleLimit} caracteres.`;
      found.title = clean;
      return clean;
    },
    /** Apaga a conversa (e fecha a sessão de agente dela, no app). */
    conversationDelete: async id => {
      if (inTauri) return call("conversation_delete", { id });
      const at = demoConversations.findIndex(c => c.id === id);
      if (at >= 0) demoConversations.splice(at, 1);
    },
    /** Estado do árbitro: quem usa o servidor e o que está disponível. */
    modeState: async () => inTauri ? call("mode_state")
      : { holder: "free", chatAvailable: true, agentAvailable: true, reason: null, queuePosition: null, serverOnline: true, reloading: null },
    /** Estado do servidor e da máquina para o painel da direita (ServerView). */
    serverSnapshot: async () => inTauri ? call("server_snapshot") : demoServerSnapshot(),
    /** A página completa do servidor (ServerDetail). */
    serverDetail: async () => inTauri ? call("server_detail") : demoServerDetail(),
    /** Uma ação no servidor (ServerAction); resolve quando ela termina e rejeita com o motivo. */
    serverAction: action => inTauri ? call("server_action", { action }) : demoServerAction(action),
    /** O Claude Desktop como a bandeja do servidor o vê (ClaudeView). */
    serverClaude: async () => inTauri ? call("server_claude") : { known: true, available: true, gatewayOk: true, detail: null },
    /** Da bandeja do Windows: mostra a janela principal e, com `route` (como "servidor"), abre essa tela. */
    trayOpen: route => inTauri ? call("tray_open", { route: route || null }) : Promise.resolve(),
    /** Da bandeja do Windows: fecha a janela flutuante. */
    trayHide: () => inTauri ? call("tray_hide") : Promise.resolve(),
    /** Escuta um evento que o app manda a esta janela (só no Tauri). */
    on: (name, handler) => inTauri && window.__TAURI__.event ? window.__TAURI__.event.listen(name, event => handler(event.payload)) : Promise.resolve(() => {}),
    /** Pinta a barra de título do Windows no tema (`dark`). Fora do Tauri não faz nada. */
    windowTheme: dark => inTauri ? call("window_theme", { dark }) : Promise.resolve(),
    /** Avisos de inicialização (cada um sai uma vez). */
    noticesTake: async () => inTauri ? call("notices_take") : [],
    /** Resposta a um pedido de permissão do agente: decision = "once" | "session" | "deny". */
    permissionAnswer: (requestId, decision) => inTauri ? call("permission_answer", { answer: { requestId, decision } }) : Promise.resolve(),
    /** Resposta a um pedido de memória: scopes = os trechos liberados (vazio = negado). */
    memoryGrantAnswer: (requestId, scopes) => inTauri ? call("memory_grant_answer", { answer: { requestId, scopes } }) : Promise.resolve(),

    /** Memórias, da mais recente para a mais antiga. */
    memoryList: async () => inTauri ? call("memory_list") : copy(demoMemory.memories),
    /** Cria (sem id) ou edita (com id) uma memória; devolve como ficou. Rejeita com o texto do erro. */
    memorySave: draft => inTauri ? call("memory_save", { draft }) : demoMemorySave(draft),
    /** Apaga uma memória. */
    memoryDelete: id => inTauri ? call("memory_delete", { id }) : demoMemoryOp(() => { demoMemory.memories = demoMemory.memories.filter(m => m.id !== id); }),
    /** Projetos, do mais recente para o mais antigo. */
    projectList: async () => inTauri ? call("project_list") : copy(demoMemory.projects),
    /** Cria (sem id) ou edita (com id) um projeto. */
    projectSave: draft => inTauri ? call("project_save", { draft }) : demoProjectSave(draft),
    /** Apaga um projeto; as memórias e as conversas dele ficam sem projeto. */
    projectDelete: id => inTauri ? call("project_delete", { id }) : demoMemoryOp(() => {
      demoMemory.projects = demoMemory.projects.filter(p => p.id !== id);
      demoMemory.memories.forEach(m => { if (m.projectId === id) m.projectId = null; });
      demoConversations.forEach(c => { if (c.projectId === id) c.projectId = null; });
    }),
    /** Perfil, ordenado pela chave. */
    profileGet: async () => inTauri ? call("profile_get") : copy(demoMemory.profile).sort((a, b) => a.key < b.key ? -1 : a.key > b.key ? 1 : 0),
    /** Cria ou substitui um fato do perfil. */
    profileSet: fact => inTauri ? call("profile_set", { fact }) : demoProfileSet(fact),
    /** Apaga um fato do perfil. */
    profileDelete: key => inTauri ? call("profile_delete", { key }) : demoMemoryOp(() => { demoMemory.profile = demoMemory.profile.filter(f => f.key !== key); }),
    /** Leituras mais recentes da auditoria (só leitura; não há como editá-la ou apagá-la). */
    auditRecent: async limit => inTauri ? call("audit_recent", { limit: limit || null }) : copy(demoMemory.audit).slice(0, limit || 50)
  };
})();
