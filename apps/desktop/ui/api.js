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
 *   ModeState   { holder: "free"|"chat"|"agent", chatAvailable, agentAvailable, reason|null, queuePosition|null, serverOnline }
 *   Memória pessoal (só o app escreve; a auditoria só se lê):
 *   MemoryNote  { id, projectId|null, title, body, tags, createdAt, updatedAt }   MemoryDraft  { id|null, projectId|null, title, body, tags }
 *   ProjectNote { id, name, summary, updatedAt }                                   ProjectDraft { id|null, name, summary }
 *   ProfileFact { key, value }
 *   AuditItem   { id, at, subject, scope: "profile"|"projects"|"memories", action, query, resultIds: string[], decision }
 */
(function () {
  const core = window.__TAURI__ && window.__TAURI__.core;
  const inTauri = Boolean(core && typeof core.invoke === "function");

  const demoModels = [
    { id: "qwen-3.8", name: "Qwen 3.8", description: "Modelo local", agentCapable: true, role: "both" },
    { id: "inkling-2-mini", name: "Inkling 2 Mini", description: "Modelo local", agentCapable: false, role: "chat" }
  ];
  const demoDefaults = {
    nickname: "Usuário", fullName: "", sendShortcut: "enter", reduceMotion: false,
    model: "qwen-3.8", agentModel: "qwen-3.8", engine: "opencode", effort: "medium", agentWorkdir: "", claudeLoadUserConfig: true
  };
  const demoChatAnswer = "Esta é uma resposta de demonstração, enviada em pedaços como o servidor local faria. Na aplicação, o modelo escolhido responde aqui, com a mesma tipografia e os controles desta conversa.";
  const demoAgentAnswer = "Vou conferir a organização do projeto e validar os testes. Antes de executar um comando, peço a sua permissão.";
  const demoCancelled = new Set();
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
  const copy = value => JSON.parse(JSON.stringify(value));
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
    modelsList: async () => inTauri ? call("models_list") : demoModels,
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
      : { holder: "free", chatAvailable: true, agentAvailable: true, reason: null, queuePosition: null, serverOnline: true },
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
