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
 *   ChatRequest { runId, mode: "chat"|"agent", conversationId, model (id), engine|null, effort, text, history }
 *               (o backend monta o histórico pelo banco das conversas e ignora `history`; mande [])
 *   Conversas guardadas (conversas.db; só texto, nunca na memória pessoal):
 *   ConversationSummary { id, title, mode: "chat"|"agent", engine|null, model|null, createdAt, updatedAt (ms Unix) }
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
    { id: "demo-interface", title: "Pensar a interface do projeto", mode: "chat", engine: null, model: "qwen-3.8", createdAt: hoursAgo(1), updatedAt: hoursAgo(1),
      messages: [
        { role: "user", content: "Como podemos deixar a interface do projeto mais tranquila de usar?" },
        { role: "assistant", content: "Podemos trazer a atmosfera do Ahri para este espaço e manter a conversa no centro da experiência." }] },
    { id: "demo-referencias", title: "Organizar minhas referências", mode: "chat", engine: null, model: "qwen-3.8", createdAt: hoursAgo(2), updatedAt: hoursAgo(2),
      messages: [
        { role: "user", content: "Me ajude a organizar minhas referências." },
        { role: "assistant", content: "Podemos reunir suas referências por assunto e registrar a ideia central de cada uma." }] },
    { id: "demo-motores", title: "Comparar os motores de agente", mode: "agent", engine: "opencode", model: "qwen-3.8", createdAt: hoursAgo(3), updatedAt: hoursAgo(3),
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
        model: req.model || null, createdAt: now, updatedAt: now, messages: [] };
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
    const found = demoModels.find(m => m.id === req.model);
    if (found) {
      const wanted = demoPrefsFor(found.id)[agent ? "agent" : "chat"].context;
      const tierName = wanted && wanted !== "auto" ? wanted : found.profile.autoCeiling;
      const first = !demoLoaded[found.id];
      const grow = !first && demoLoaded[found.id] !== tierName && wanted && wanted !== "auto";
      const info = found.profile.tiers.find(t => t.name === (grow || first ? tierName : demoLoaded[found.id])) || found.profile.tiers[0];
      demoLoaded[found.id] = info.name;
      onEvent({ type: "context", tier: info.name, window: info.tokens, event: first ? "cold" : grow ? "grow" : "none" });
      if (first || grow) await sleep(1400);
    }
    const words = (agent ? demoAgentAnswer : demoChatAnswer).split(" ");
    let reply = "";
    for (const word of words) {
      if (demoCancelled.delete(req.runId)) {
        if (reply.trim()) demoRecord(req, "assistant", reply.trim());
        onEvent({ type: "done", reason: "cancelled" }); return;
      }
      await sleep(35);
      reply += word + " ";
      onEvent({ type: "delta", text: word + " " });
    }
    demoRecord(req, "assistant", reply.trim());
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
    /** As conversas guardadas, da mais recente para a mais antiga (até `limit`, padrão 50). */
    conversationList: async limit => inTauri ? call("conversation_list", { limit: limit || null })
      : demoConversations.slice(0, limit || 50).map(summaryOf),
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
    /** Apaga um projeto; as memórias dele ficam sem projeto. */
    projectDelete: id => inTauri ? call("project_delete", { id }) : demoMemoryOp(() => {
      demoMemory.projects = demoMemory.projects.filter(p => p.id !== id);
      demoMemory.memories.forEach(m => { if (m.projectId === id) m.projectId = null; });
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
