"use strict";
/*
 * Projetos, no jeito dos assistentes conhecidos: uma página com os projetos em cartões e uma
 * página por projeto, com as conversas e as memórias dele e, ao lado, "Sobre o projeto" (nome e
 * descrição, o que um agente lê) e a exclusão. Também desenha a lista de projetos da barra lateral.
 * "Nova conversa" no projeto abre o início com o projeto marcado (window.ProjectHome): a conversa
 * nasce nele. O projeto não entra no prompt; um agente só lê a memória com a concessão do dono.
 * Cada projeto é a rota "p-<id>" (vista "projeto"). Os dados vêm do MemoryKit (memoria.js).
 * Todo texto entra no DOM por textContent.
 */
(() => {
  const K = window.MemoryKit;
  const { h, state } = K;
  const routeOf = id => "p-" + id;
  const sidebar = document.querySelector("#project-list");
  const index = document.querySelector(".projects-page");
  const detail = document.querySelector(".project-page");
  let query = "";
  let deleting = false;

  const currentId = () => (routes[activeRoute] && routes[activeRoute].projectId) || null;
  const current = () => state.data.projects.find(p => p.id === currentId()) || null;
  const notesOf = id => state.data.memories.filter(note => note.projectId === id);
  const countText = n => n === 1 ? "1 memória" : `${n} memórias`;

  /* ---- Rotas ---- */
  function registerRoutes() {
    const ids = new Set(state.data.projects.map(p => routeOf(p.id)));
    Object.keys(routes).filter(route => route.startsWith("p-") && !ids.has(route)).forEach(route => { delete routes[route]; });
    state.data.projects.forEach(p => { routes[routeOf(p.id)] = { view: "projeto", title: p.name, context: "Projetos", projectId: p.id }; });
    const wanted = location.hash.slice(1);
    if (wanted.startsWith("p-") && activeRoute !== wanted) {
      // aberto antes de os projetos chegarem, ou apagado: mostra o projeto, ou volta à lista
      if (routes[wanted]) show(wanted); else if (state.loaded.projects) navigate("projetos");
    }
    if (routes[activeRoute] && routes[activeRoute].projectId) document.querySelector("#page-title").textContent = routes[activeRoute].title;
  }

  /* ---- Barra lateral ---- */
  function renderSidebar() {
    const items = state.data.projects.map(p => h("a", { class: "pg-nav__item", href: "#" + routeOf(p.id), "data-chat-route": routeOf(p.id), title: p.summary || p.name },
      icon("#i-folder"), h("span", { class: "pg-nav__text", text: p.name })));
    sidebar.replaceChildren(...(items.length ? items : [h("p", { class: "nav-empty", text: "Nenhum projeto ainda." })]));
    markCurrentRoute();
  }

  /* ---- Página "Projetos" ---- */
  const grid = index.querySelector("#prj-grid");
  const gridState = index.querySelector("#prj-state");
  const create = index.querySelector("#prj-create");
  const createName = create.querySelector("#prj-create-name");
  const createSummary = create.querySelector("#prj-create-summary");
  const createError = create.querySelector("#prj-create-error");
  function renderIndex() {
    grid.replaceChildren();
    if (!state.loaded.projects) { K.setState(gridState, "Carregando…"); return; }
    if (state.errors.projects) { K.setState(gridState, state.errors.projects, () => K.reload("projects")); return; }
    const normalize = text => String(text).normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
    const items = state.data.projects.filter(p => !query || normalize(p.name + " " + p.summary).includes(normalize(query)));
    if (!items.length) {
      K.setState(gridState, state.data.projects.length ? "Nenhum projeto encontrado para essa busca."
        : "Nenhum projeto ainda. Crie um para guardar o contexto de um trabalho: o que ele é, o estado e o que você já decidiu.");
      return;
    }
    K.setState(gridState, "");
    items.forEach(p => {
      const notes = notesOf(p.id).length;
      grid.append(h("li", null, h("a", { class: "prj-card", href: "#" + routeOf(p.id) },
        h("span", { class: "prj-card__icon", "aria-hidden": "true" }, icon("#i-folder")),
        h("strong", { class: "prj-card__name", text: p.name }),
        h("span", { class: "prj-card__summary", text: p.summary || "Sem descrição ainda." }),
        h("span", { class: "prj-card__meta", text: `${countText(notes)} · alterado ${K.whenText(p.updatedAt)}` }))));
    });
  }
  function openCreate() {
    create.hidden = false; createError.hidden = true;
    createName.value = ""; createSummary.value = "";
    createName.focus();
  }
  index.querySelector("#prj-new").addEventListener("click", openCreate);
  index.querySelector("#prj-create-cancel").addEventListener("click", () => { create.hidden = true; });
  create.addEventListener("keydown", event => { if (event.key === "Escape") { event.stopPropagation(); create.hidden = true; } });
  create.addEventListener("submit", event => {
    event.preventDefault();
    const name = createName.value.trim();
    if (!name) { createError.hidden = false; createError.textContent = "Dê um nome ao projeto."; createName.focus(); return; }
    const button = create.querySelector('[type="submit"]');
    button.disabled = true;
    Api.projectSave({ id: null, name, summary: createSummary.value }).then(saved => {
      create.hidden = true; button.disabled = false;
      toast("Projeto criado.");
      return K.reload("projects").then(() => navigate(routeOf(saved.id)));
    }).catch(problem => { button.disabled = false; createError.hidden = false; createError.textContent = K.message(problem); });
  });
  index.querySelector("#prj-search").addEventListener("input", event => { query = event.target.value; renderIndex(); });

  /* ---- Página de um projeto ---- */
  const notesList = detail.querySelector("#prj-notes");
  const notesState = detail.querySelector("#prj-notes-state");
  const composer = K.createComposer(detail.querySelector("#prj-composer-slot"), { fixedProject: currentId });
  const aboutForm = detail.querySelector("#prj-about");
  const aboutName = aboutForm.querySelector("#prj-about-name");
  const aboutSummary = aboutForm.querySelector("#prj-about-summary");
  const aboutSave = aboutForm.querySelector("#prj-about-save");
  const aboutStatus = aboutForm.querySelector("#prj-about-status");
  const aboutError = aboutForm.querySelector("#prj-about-error");
  const aboutCount = aboutForm.querySelector("#prj-about-count");
  const dangerActions = detail.querySelector("#prj-danger-actions");
  const deleteButton = detail.querySelector("#prj-delete");
  let shownId = null;   // projeto cujos campos estão no formulário
  let aboutDirty = false;

  function renderNotes(project) {
    notesList.replaceChildren();
    const notes = notesOf(project.id);
    if (!notes.length) { K.setState(notesState, "Nenhuma memória neste projeto ainda. Guarde as decisões e o que você quer que um agente saiba sobre ele."); return; }
    K.setState(notesState, "");
    notes.forEach(note => notesList.append(K.noteCard(note, { onEdit: composer.open, showProject: false, rerender: renderDetail })));
  }
  function updateCount() { aboutCount.textContent = `${[...aboutSummary.value].length} / 1000`; }
  function renderDetail() {
    const project = current();
    if (!project) return;
    detail.querySelector("#prj-name").textContent = project.name;
    detail.querySelector("#prj-meta").textContent = `${countText(notesOf(project.id).length)} · alterado ${K.whenText(project.updatedAt)}`;
    if (shownId !== project.id || !aboutDirty) {
      if (shownId !== project.id) { composer.close(); deleting = false; aboutStatus.textContent = ""; }
      shownId = project.id; aboutDirty = false;
      aboutName.value = project.name; aboutSummary.value = project.summary || "";
      aboutSave.disabled = true; aboutError.hidden = true;
      updateCount();
    }
    renderNotes(project);
    renderDanger(project);
  }
  aboutForm.addEventListener("input", () => { aboutDirty = true; aboutSave.disabled = false; aboutStatus.textContent = ""; updateCount(); });
  aboutForm.addEventListener("submit", event => {
    event.preventDefault();
    const project = current();
    if (!project) return;
    const name = aboutName.value.trim();
    if (!name) { aboutError.hidden = false; aboutError.textContent = "O projeto precisa de um nome."; aboutName.focus(); return; }
    aboutSave.disabled = true; aboutError.hidden = true;
    Api.projectSave({ id: project.id, name, summary: aboutSummary.value }).then(() => {
      aboutDirty = false; aboutStatus.textContent = "Salvo.";
      return K.reload("projects");
    }).catch(problem => { aboutSave.disabled = false; aboutError.hidden = false; aboutError.textContent = K.message(problem); });
  });

  function renderDanger(project) {
    if (!deleting) { dangerActions.replaceChildren(deleteButton); return; }
    const cancel = h("button", { type: "button", class: "pg-btn", text: "Cancelar" });
    const confirm = h("button", { type: "button", class: "pg-btn pg-btn--filled", text: "Apagar" });
    dangerActions.replaceChildren(h("span", { class: "mem-confirm__text", text: `Apagar "${project.name}"? Não dá para desfazer.` }), cancel, confirm);
    cancel.addEventListener("click", () => { deleting = false; renderDanger(project); deleteButton.focus(); });
    confirm.addEventListener("click", () => {
      confirm.disabled = true;
      Api.projectDelete(project.id).then(() => {
        deleting = false; toast("Projeto apagado.");
        navigate("projetos");
        return K.reload("projects", "memories");
      }).catch(problem => { confirm.disabled = false; failure(K.message(problem)); });
    });
    cancel.focus();
  }
  deleteButton.addEventListener("click", () => { deleting = true; const project = current(); if (project) renderDanger(project); });
  detail.querySelector("#prj-note-new").addEventListener("click", () => composer.open(null));

  /* ---- Conversas do projeto ---- */
  const convList = detail.querySelector("#prj-convs");
  const convState = detail.querySelector("#prj-convs-state");
  let convFor = null;   // projeto cuja lista está na tela
  let convToken = 0;    // só a resposta mais recente desenha
  function loadConversations(project) {
    const token = ++convToken;
    if (convFor !== project.id) { convList.replaceChildren(); K.setState(convState, "Carregando…"); }
    convFor = project.id;
    Api.conversationList(100, project.id).then(list => {
      if (token === convToken) renderConversations(list);
    }).catch(problem => {
      if (token === convToken) K.setState(convState, K.message(problem), () => loadConversations(project));
    });
  }
  function renderConversations(list) {
    convList.replaceChildren();
    if (!list.length) {
      K.setState(convState, "Nenhuma conversa neste projeto ainda. Comece uma aqui ou mova uma conversa pelo menu dela, na barra lateral.");
      return;
    }
    K.setState(convState, "");
    list.forEach(c => convList.append(h("li", null, h("a", { class: "prj-conv", href: "#c-" + c.id, "data-chat-route": "c-" + c.id },
      c.mode === "agent" && icon("#i-agent"),
      h("span", { class: "prj-conv__title", text: c.title }),
      h("time", { class: "prj-conv__when", datetime: new Date(c.updatedAt).toISOString(), title: "Última mensagem em " + K.formatTime(c.updatedAt), text: K.whenText(c.updatedAt) })))));
  }
  // as conversas mudaram (envio terminou, conversa movida, renomeada ou apagada)
  document.addEventListener("ia:conversations", () => { const project = current(); if (project) loadConversations(project); });

  /* Nova conversa no projeto: o início abre com o projeto marcado, e a conversa nasce nele. */
  let homeProject = null;
  window.ProjectHome = { current: () => homeProject };
  function markHome() {
    if (activeRoute === "inicio" && homeProject) document.querySelector("#page-title").textContent = `Nova conversa em ${homeProject.name}`;
  }
  detail.querySelector("#prj-chat-new").addEventListener("click", () => {
    const project = current();
    if (!project) return;
    document.querySelector("[data-new]").click();   // limpa o início, volta ao Chat e leva para lá
    homeProject = { id: project.id, name: project.name };
    markHome();
  });
  // "Novo" (e Ctrl+K) é uma conversa sem projeto: limpa antes de o início abrir
  document.addEventListener("click", event => { if (event.target.closest && event.target.closest("[data-new]")) homeProject = null; }, true);
  document.addEventListener("ia:route", event => {
    if (event.detail.route === "inicio") markHome(); else homeProject = null;
  });

  /* ---- Ligações ---- */
  function renderAll() {
    registerRoutes();
    renderSidebar();
    renderIndex();
    if (current()) renderDetail();
  }
  K.onChange(renderAll);
  document.addEventListener("ia:route", () => { const project = current(); if (project) { renderDetail(); loadConversations(project); } });
  // a lista da barra lateral aparece desde a abertura do app
  K.loadSection("projects").then(() => K.loadSection("memories")).then(renderAll);
})();
