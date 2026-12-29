use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Processo {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub lower: String,
    pub path: String,
    pub session: Option<u32>,
    pub is_system: Option<bool>,
    pub command_line: String,
    /// Memoria em bytes, como no Python.
    pub memory: u64,
}
impl Processo {
    pub fn novo(pid: u32, parent: u32, name: &str) -> Self {
        Self { pid, parent, name: name.to_string(), lower: name.to_lowercase(), ..Default::default() }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filho {
    pub name: String,
    pub lower: String,
    pub pids: Vec<u32>,
    pub memory: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grupo {
    pub name: String,
    pub lower: String,
    pub pids: Vec<u32>,
    pub memory: u64,
    pub path: String,
    pub has_window: bool,
    pub parents: Vec<u32>,
    pub filhos: Vec<Filho>,
    pub is_webview: bool,
    pub owner: String,
    pub orphan: bool,
}
