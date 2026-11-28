"use strict";
/*
 * Tela de memória: perfil, projetos, memórias e auditoria.
 * Só o app escreve no banco; a auditoria só se lê. Todo texto entra no DOM por textContent
 * (a CSP não deixa HTML montado por texto, atributo style nem handler inline).
 * Carregado depois de ligacao.js, que oferece toast(), failure(), icon(), navigate() e Api.
 */
(() => {
  const manage = document.querySelector("#mem-manage");
  const tabs = [...manage.querySelectorAll("[data-mem-tab]")];
  const panels = [...manage.querySelectorAll("[data-mem-panel]")];
  const state = {
    data: { profile: [], projects: [], memories: [], audit: [] },
    loaded: { profile: false, projects: false, memories: false, audit: false },
    errors: { profile: "", projects: "", memories: "", audit: "" },
    tab: "profile", query: "", refreshing: null, lastRefresh: 0
  };
  let editing = null;      // { name, item } enquanto um formulário está aberto
  let confirming = null;   // { name, key } enquanto uma exclusão espera confirmação

  const counts = {
    profile: ["fato", "fatos"], projects: ["projeto", "projetos"], memories: ["memória", "memórias"], audit: ["leitura", "leituras"]
  };
  const plural = (name, n) => `${n} ${counts[name][n === 1 ? 0 : 1]}`;
  const normalize = text => String(text).normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

  function h(tag, attrs, ...children) {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(attrs || {})) {
      if (value === null || value === undefined || value === false) continue;
      if (key === "class") el.className = value;
      else if (key === "text") el.textContent = value;
      else el.setAttribute(key, value === true ? "" : String(value));
    }
    el.append(...children.flat().filter(child => child !== null && child !== undefined && child !== false));
    return el;
  }
  const message = error => typeof error === "string" ? error : (error && error.message) || "Algo deu errado.";
  const shorten = (text, max) => { const chars = [...String(text)]; return chars.length > max ? chars.slice(0, max - 1).join("") + "…" : chars.join(""); };
  function formatTime(iso) {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return String(iso);
    return date.toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" });
  }

  /* ---- O que cada seção edita ---- */
  const sections = {
    profile: {
      load: () => Api.profileGet(),
      key: item => item.key,
      title: item => item.key,
      text: item => item.value,
      meta: () => "",
      empty: "Nenhum fato no perfil ainda. Adicione o que o modelo deve saber sobre você.",
      noun: "este fato",
      formTitle: ["Novo fato", "Editar fato"],
      fields: [
        { name: "key", label: "Chave", max: 64, missing: "Preencha a chave.", lockWhenEditing: true, hint: "Um nome curto, como nome, cidade ou idioma. Para trocar a chave, apague o fato e crie outro." },
        { name: "value", label: "Valor", kind: "textarea", rows: 3, max: 2000, missing: "Preencha o valor." }
      ],
      values: item => ({ key: item ? item.key : "", value: item ? item.value : "" }),
      save: values => Api.profileSet({ key: values.key, value: values.value }),
      remove: item => Api.profileDelete(item.key),
      saved: "Fato salvo."
    },
    projects: {
      load: () => Api.projectList(),
      key: item => String(item.id),
      title: item => item.name,
      text: item => item.summary,
      meta: item => "Alterado em " + formatTime(item.updatedAt),
      empty: "Nenhum projeto ainda. Cadastre os que o modelo deve conhecer.",
      noun: "este projeto",
      formTitle: ["Novo projeto", "Editar projeto"],
      removeNote: "As memórias dele ficam sem projeto.",
      fields: [
        { name: "name", label: "Nome", max: 120, missing: "Preencha o nome." },
        { name: "summary", label: "Resumo", kind: "textarea", rows: 4, max: 1000 }
      ],
      values: item => ({ name: item ? item.name : "", summary: item ? item.summary : "" }),
      save: (values, item) => Api.projectSave({ id: item ? item.id : null, name: values.name, summary: values.summary }),
      remove: item => Api.projectDelete(item.id),
      saved: "Projeto salvo."
    },
    memories: {
      load: () => Api.memoryList(),
      key: item => String(item.id),
      title: item => item.title,
      text: item => item.body,
      meta: item => [projectName(item.projectId), item.tags && "#" + item.tags.split(/\s+/).join(" #"), "Alterada em " + formatTime(item.updatedAt)].filter(Boolean).join(" · "),
      empty: "Nenhuma memória ainda. Guarde ideias e aprendizados para retomar depois.",
      noun: "esta memória",
      formTitle: ["Nova memória", "Editar memória"],
      fields: [
        { name: "title", label: "Título", max: 200, missing: "Preencha o título." },
        { name: "body", label: "Texto", kind: "textarea", rows: 6, max: 8000 },
        { name: "tags", label: "Etiquetas", max: 200, hint: "Separadas por espaço, como cozinha receita." },
        { name: "projectId", label: "Projeto", kind: "project" }
      ],
      values: item => ({ title: item ? item.title : "", body: item ? item.body : "", tags: item ? item.tags : "", projectId: item && item.projectId !== null ? String(item.projectId) : "" }),
      save: (values, item) => Api.memorySave({
        id: item ? item.id : null, title: values.title, body: values.body, tags: values.tags,
        projectId: values.projectId === "" ? null : Number(values.projectId)
      }),
      remove: item => Api.memoryDelete(item.id),
      saved: "Memória salva."
    }
  };
  function projectName(id) {
    if (id === null || id === undefined) return "";
    const project = state.data.projects.find(item => item.id === id);
    return project ? project.name : "";
  }

  /* ---- Abas ---- */
  function selectTab(name, focus) {
    state.tab = name;
    tabs.forEach(tab => {
      const on = tab.dataset.memTab === name;
      tab.setAttribute("aria-selected", String(on));
      tab.tabIndex = on ? 0 : -1;
      if (on && focus) tab.focus();
    });
    panels.forEach(panel => { panel.hidden = panel.dataset.memPanel !== name; });
    if (name === "audit") loadSection("audit").then(() => renderAll());
  }
  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => selectTab(tab.dataset.memTab, false));
    tab.addEventListener("keydown", event => {
      const move = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
      let next = move === undefined ? null : (index + move + tabs.length) % tabs.length;
      if (event.key === "Home") next = 0;
      if (event.key === "End") next = tabs.length - 1;
      if (next === null) return;
      event.preventDefault();
      selectTab(tabs[next].dataset.memTab, true);
    });
  });

  /* ---- Carregar ---- */
  function loadSection(name) {
    const load = name === "audit" ? () => Api.auditRecent(100) : sections[name].load;
    return load().then(rows => {
      state.data[name] = rows; state.errors[name] = ""; state.loaded[name] = true;
    }).catch(error => {
      state.errors[name] = message(error); state.loaded[name] = true;
    });
  }
  function refresh(force) {
    if (state.refreshing) return state.refreshing;
    if (!force && Date.now() - state.lastRefresh < 1500) return Promise.resolve();
    state.refreshing = Promise.all(["profile", "projects", "memories", "audit"].map(loadSection)).then(() => {
      state.lastRefresh = Date.now(); state.refreshing = null; renderAll();
    });
    return state.refreshing;
  }

  /* ---- Desenhar ---- */
  function renderCounts() {
    ["profile", "projects", "memories"].forEach(name => {
      const known = state.loaded[name] && !state.errors[name];
      const n = state.data[name].length;
      document.querySelectorAll(`[data-mem-count="${name}"]`).forEach(el => { el.textContent = known ? " · " + n : ""; });
      document.querySelectorAll(`[data-settings-mem-count="${name}"]`).forEach(el => { el.textContent = known ? plural(name, n) : "—"; });
      manage.querySelector(`[data-mem-tab-count="${name}"]`).textContent = known ? String(n) : "";
    });
    manage.querySelector('[data-mem-tab-count="audit"]').textContent = state.loaded.audit && !state.errors.audit ? String(state.data.audit.length) : "";
    const last = state.data.audit[0];
    document.querySelector("#settings-mem-last").textContent = last ? `${formatTime(last.at)} · ${last.subject}` : (state.loaded.audit && !state.errors.audit ? "Nenhuma leitura ainda" : "—");
  }

  function setState(name, text, retry) {
    const el = manage.querySelector(`[data-mem-state="${name}"]`);
    el.replaceChildren();
    el.hidden = !text;
    el.dataset.kind = retry ? "error" : "info";
    if (!text) return;
    el.append(text);
    if (retry) {
      const again = h("button", { type: "button", class: "pg-btn", text: "Tentar de novo" });
      again.addEventListener("click", () => { setState(name, "Carregando…"); loadSection(name).then(renderAll); });
      el.append(" ", again);
    }
  }

  function renderSection(name) {
    const list = manage.querySelector(`[data-mem-list="${name}"]`);
    const cfg = sections[name];
    list.replaceChildren();
    if (!state.loaded[name]) { setState(name, "Carregando…"); return; }
    if (state.errors[name]) { setState(name, state.errors[name], true); return; }
    let items = state.data[name];
    if (name === "memories" && state.query) {
      const query = normalize(state.query);
      items = items.filter(item => normalize(item.title + " " + item.body + " " + item.tags).includes(query));
    }
    if (!items.length) {
      setState(name, state.data[name].length ? "Nenhuma memória encontrada para essa busca." : cfg.empty);
      return;
    }
    setState(name, "");
    items.forEach(item => list.append(renderItem(name, item)));
  }

  function renderItem(name, item) {
    const cfg = sections[name];
    const key = cfg.key(item);
    const li = h("li", { class: "mem-item", "data-key": key });
    const body = cfg.text(item);
    const meta = cfg.meta(item);
    li.append(h("div", { class: "mem-item__main" },
      h("strong", { class: "mem-item__title", text: cfg.title(item) }),
      body ? h("p", { class: "mem-item__text", text: body }) : null,
      meta ? h("p", { class: "mem-item__meta", text: meta }) : null));
    const actions = h("div", { class: "mem-item__actions" });
    li.append(actions);
    if (confirming && confirming.name === name && confirming.key === key) {
      const cancel = h("button", { type: "button", class: "pg-btn", text: "Cancelar" });
      const confirm = h("button", { type: "button", class: "pg-btn pg-btn--filled", text: "Apagar" });
      const note = h("span", { class: "mem-confirm__text", text: `Apagar ${cfg.noun}? Isso não pode ser desfeito.${cfg.removeNote ? " " + cfg.removeNote : ""}` });
      const group = h("div", { class: "mem-confirm", role: "group", "aria-label": `Confirmar a exclusão de ${cfg.noun}` }, note, cancel, confirm);
      actions.replaceChildren(group);
      cancel.addEventListener("click", () => { confirming = null; renderSection(name); focusItem(name, key, "[data-mem-delete]"); });
      confirm.addEventListener("click", () => remove(name, item, confirm));
      group.addEventListener("keydown", event => { if (event.key === "Escape") { event.stopPropagation(); cancel.click(); } });
      queueMicrotask(() => cancel.focus());
    } else {
      const edit = h("button", { type: "button", class: "pg-btn mem-btn", "data-mem-edit": true, "aria-label": `Editar ${cfg.title(item)}`, text: "Editar" });
      const del = h("button", { type: "button", class: "pg-btn mem-btn", "data-mem-delete": true, "aria-label": `Apagar ${cfg.title(item)}`, text: "Apagar" });
      edit.addEventListener("click", () => openForm(name, item));
      del.addEventListener("click", () => { confirming = { name, key }; renderSection(name); });
      actions.append(edit, del);
    }
    return li;
  }
  function focusItem(name, key, selector) {
    const li = [...manage.querySelectorAll(`[data-mem-list="${name}"] .mem-item`)].find(el => el.dataset.key === key);
    const target = li && li.querySelector(selector);
    if (target) target.focus();
  }

  /* ---- Auditoria (só leitura) ---- */
  const scopeLabels = { profile: "o perfil", projects: "os projetos", memories: "as memórias" };
  const decisionLabels = {
    allow_once: "Permitido uma vez", allow_session: "Permitido na sessão", allow_session_cached: "Permitido (já liberado)",
    deny: "Negado", deny_timeout: "Negado: sem resposta", deny_bad_token: "Negado: pedido inválido",
    deny_malformed: "Negado: pedido inválido", deny_session_gone: "Negado: sessão encerrada",
    delivery_unconfirmed: "Entrega não confirmada"
  };
  function decisionInfo(decision) {
    const label = decisionLabels[decision] || (decision.startsWith("delivered_") ? "Aviso de entrega ignorado" : decision || "Sem decisão");
    const outcome = decision.startsWith("allow") ? "allowed" : decision.startsWith("deny") ? "denied" : "other";
    return { label, outcome };
  }
  function deliveredChip(scope, id) {
    let text = id; let title = id;
    if (scope === "memories" && /^\d+$/.test(id)) {
      const note = state.data.memories.find(item => String(item.id) === id);
      if (note) { text = shorten(note.title, 32); title = `${note.title} (#${id})`; }
      else if (state.loaded.memories && !state.errors.memories) { text = `#${id} (apagada)`; title = `Memória ${id}, que já foi apagada`; }
      else text = "#" + id;
    } else if (scope === "projects" && /^\d+$/.test(id)) {
      const project = state.data.projects.find(item => String(item.id) === id);
      if (project) { text = shorten(project.name, 32); title = `${project.name} (#${id})`; }
      else text = "#" + id;
    }
    return h("li", { class: "mem-id", title, text });
  }
  function renderAudit() {
    const list = manage.querySelector('[data-mem-list="audit"]');
    list.replaceChildren();
    if (!state.loaded.audit) { setState("audit", "Carregando…"); return; }
    if (state.errors.audit) { setState("audit", state.errors.audit, true); return; }
    if (!state.data.audit.length) { setState("audit", "Nenhuma leitura registrada ainda. Quando um agente pedir sua memória, o pedido aparece aqui."); return; }
    setState("audit", "");
    state.data.audit.forEach(row => {
      const info = decisionInfo(row.decision);
      const badge = h("span", { class: "pg-badge mem-outcome", "data-outcome": info.outcome }, info.outcome === "other" ? null : icon(info.outcome === "allowed" ? "#i-check" : "#i-close"), info.label);
      const scope = scopeLabels[row.scope] || `um escopo inválido (${shorten(row.scope, 24)})`;
      const what = h("p", { class: "mem-audit__what" }, `Pediu ler ${scope} com `, h("span", { class: "pg-mono mem-code", text: row.action || "—" }), row.query ? ` · busca “${shorten(row.query, 120)}”` : "");
      const li = h("li", { class: "mem-item mem-audit", "data-outcome": info.outcome },
        h("div", { class: "mem-audit__head" }, badge, h("strong", { class: "mem-audit__who", text: row.subject || "Quem pediu: desconhecido" }), h("time", { datetime: row.at, text: formatTime(row.at) })),
        what);
      if (row.resultIds.length) {
        const shown = row.resultIds.slice(0, 12);
        const rest = row.resultIds.length - shown.length;
        const ids = h("ul", { class: "mem-ids", "aria-label": `Entregue: ${row.resultIds.length}` }, shown.map(id => deliveredChip(row.scope, id)));
        if (rest > 0) ids.append(h("li", { class: "mem-id", text: `+${rest}` }));
        li.append(h("div", { class: "mem-audit__result" }, h("span", { class: "mem-audit__label", text: "Entregue" }), ids));
      } else if (info.outcome === "allowed") {
        li.append(h("p", { class: "mem-item__meta", text: "Nenhum resultado registrado para esta leitura." }));
      }
      list.append(li);
    });
  }

  function renderAll() {
    renderCounts();
    ["profile", "projects", "memories"].forEach(renderSection);
    renderAudit();
    if (editing && editing.name === "memories") fillProjectOptions();
  }

  /* ---- Formulários ---- */
  function buildForm(name) {
    const form = manage.querySelector(`[data-mem-form="${name}"]`);
    const cfg = sections[name];
    const fields = cfg.fields.map(field => {
      const id = `mem-f-${name}-${field.name}`;
      let control;
      if (field.kind === "textarea") control = h("textarea", { class: "settings-input", id, name: field.name, rows: field.rows, maxlength: field.max });
      else if (field.kind === "project") {
        control = h("select", { id, name: field.name });
        control = h("div", { class: "select-wrap" }, control, icon("#i-chevron"));
      } else control = h("input", { class: "settings-input", id, name: field.name, type: "text", maxlength: field.max, autocomplete: "off", spellcheck: "false" });
      return h("div", { class: "mem-field" }, h("label", { for: id, text: field.label }), control, field.hint ? h("small", { text: field.hint }) : null);
    });
    const error = h("p", { class: "settings-error mem-error", role: "alert", hidden: true });
    const save = h("button", { type: "submit", class: "pg-btn pg-btn--filled", text: "Salvar" });
    const cancel = h("button", { type: "button", class: "pg-btn", text: "Cancelar" });
    form.append(h("h3", { class: "mem-form__title" }), ...fields, error, h("div", { class: "mem-form__actions" }, cancel, save));
    cancel.addEventListener("click", () => closeForm(true));
    form.addEventListener("keydown", event => { if (event.key === "Escape") { event.stopPropagation(); closeForm(true); } });
    form.addEventListener("submit", event => { event.preventDefault(); submit(name, form, error, save); });
  }
  function fillProjectOptions() {
    const select = manage.querySelector("#mem-f-memories-projectId");
    if (!select) return;
    const current = select.value;
    select.replaceChildren(new Option("Sem projeto", ""), ...state.data.projects.map(project => new Option(project.name, String(project.id))));
    select.value = [...select.options].some(option => option.value === current) ? current : "";
  }
  function openForm(name, item) {
    if (editing) closeForm(false);
    confirming = null; renderSection(name);
    const form = manage.querySelector(`[data-mem-form="${name}"]`);
    const cfg = sections[name];
    editing = { name, item: item || null };
    if (name === "memories") fillProjectOptions();
    const values = cfg.values(item || null);
    cfg.fields.forEach(field => {
      const control = form.elements[field.name];
      control.value = values[field.name];
      control.readOnly = Boolean(item && field.lockWhenEditing);
    });
    form.querySelector(".mem-form__title").textContent = cfg.formTitle[item ? 1 : 0];
    const error = form.querySelector(".mem-error");
    error.hidden = true; error.textContent = "";
    form.hidden = false;
    form.querySelector('[type="submit"]').disabled = false;
    const first = cfg.fields.find(field => !(item && field.lockWhenEditing));
    form.elements[first.name].focus();
    form.scrollIntoView({ block: "nearest" });
  }
  function closeForm(restoreFocus) {
    if (!editing) return;
    const { name, item } = editing;
    const form = manage.querySelector(`[data-mem-form="${name}"]`);
    form.hidden = true;
    editing = null;
    if (restoreFocus) {
      const key = item ? sections[name].key(item) : null;
      if (key) focusItem(name, key, "[data-mem-edit]");
      else manage.querySelector(`[data-mem-new="${name}"]`).focus();
    }
  }
  function submit(name, form, error, save) {
    const cfg = sections[name];
    const values = {};
    cfg.fields.forEach(field => { values[field.name] = form.elements[field.name].value; });
    const empty = cfg.fields.find(field => field.missing && !values[field.name].trim());
    if (empty) {
      error.hidden = false; error.textContent = empty.missing;
      form.elements[empty.name].focus();
      return;
    }
    error.hidden = true;
    save.disabled = true;
    const item = editing && editing.item;
    cfg.save(values, item).then(() => {
      toast(cfg.saved);
      const key = item ? cfg.key(item) : null;
      closeForm(false);
      return loadSection(name).then(() => { renderAll(); if (key) focusItem(name, key, "[data-mem-edit]"); else manage.querySelector(`[data-mem-new="${name}"]`).focus(); });
    }).catch(problem => {
      save.disabled = false;
      error.hidden = false; error.textContent = message(problem);
    });
  }
  function remove(name, item, button) {
    const cfg = sections[name];
    button.disabled = true;
    cfg.remove(item).then(() => {
      confirming = null;
      toast("Apagado.");
      const reload = name === "projects" ? ["projects", "memories"] : [name];
      return Promise.all(reload.map(loadSection));
    }).then(() => {
      renderAll();
      manage.querySelector(`[data-mem-new="${name}"]`).focus();
    }).catch(problem => { button.disabled = false; failure(message(problem)); });
  }

  /* ---- Ligações ---- */
  Object.keys(sections).forEach(buildForm);
  manage.querySelectorAll("[data-mem-new]").forEach(button => button.addEventListener("click", () => openForm(button.dataset.memNew, null)));
  manage.querySelector("#mem-search").addEventListener("input", event => { state.query = event.target.value; renderSection("memories"); });
  manage.querySelector("#mem-audit-refresh").addEventListener("click", () => {
    setState("audit", "Atualizando…");
    loadSection("audit").then(() => { renderAll(); toast("Auditoria atualizada."); });
  });

  // a página de memória abriu: recarrega o que está guardado
  const app = document.querySelector("#app");
  new MutationObserver(() => { if (app.dataset.view === "memoria") refresh(false); }).observe(app, { attributes: true, attributeFilter: ["data-view"] });
  // a aba Memória das configurações abriu: atualiza os números
  const settingsPanel = document.querySelector("#settings-memoria");
  new MutationObserver(() => { if (!settingsPanel.hidden) refresh(false); }).observe(settingsPanel, { attributes: true, attributeFilter: ["hidden"] });
  document.querySelector("#open-memory-manage").addEventListener("click", () => { dialog.close(); navigate("memoria"); selectTab("profile", false); });
  document.querySelector("#open-memory-audit").addEventListener("click", () => { dialog.close(); navigate("memoria"); selectTab("audit", false); });
  renderAll();
  if (app.dataset.view === "memoria" || !settingsPanel.hidden) refresh(true);
})();
