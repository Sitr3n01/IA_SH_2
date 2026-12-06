/* Ponte presa ao Llama Chat b12973. Relê os ajustes sem desmontar o editor ou a resposta. */
import { Vt as settings, Wt as server, mt as navigation } from "../_app/immutable/chunks/TtCsTxBZ.js";

export function setSidebar(expanded) {
  navigation.isSidebarExpanded = expanded;
}

export function readSettings() {
  settings.loadConfig();
}

export async function readModel() {
  await server.fetch({ background: true });
}
