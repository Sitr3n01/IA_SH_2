//! Motores de agente do IA_SH_2.
//!
//! Hoje: o executor ACP genérico ([`acp`]) e o lançador do OpenCode ([`opencode`]).
//! Claude (`claude-agent-acp`), Codex (`codex-acp`) e Hermes entram pelo mesmo executor.

pub mod acp;
pub mod catalog;
pub mod launch;
pub mod opencode;

pub use acp::{
    AcpCommand, EngineEvent, EventSink, PermissionPolicy, PermissionRecord, RunReport,
    probe_initialize, run_single_prompt,
};
pub use catalog::{EngineKind, launch_command};
pub use launch::{ModelEndpoint, isolated_command};
