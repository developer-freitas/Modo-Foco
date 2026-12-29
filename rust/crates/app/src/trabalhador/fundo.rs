//! Afinidade de núcleos e prioridade de disco do fundo, com restauração.

use super::*;

impl Trabalhador {
    /// Afinidade e disco do fundo: só quem poderia ser limitado,
    /// original lido antes, restaura ao desligar/entrar no perfil.
    pub(crate) fn ciclo_fundo(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let quer_afinidade = cfg
            .config
            .get("afinidade_ligada")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let quer_disco = cfg
            .config
            .get("prioridade_disco_ligada")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !quer_afinidade && !quer_disco {
            self.restaurar_fundo();
            return;
        }
        let permitidos_base = cfg.permitidos.clone();
        let nucleos_fundo = cfg
            .config
            .get("afinidade_nucleos_fundo")
            .and_then(|v| v.as_i64())
            .unwrap_or(2);
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = modo_foco_core::groups::group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = expand_webview_allowed(&permitidos_base, &grupos);
        let by_pid: HashMap<u32, &ProcessoCore> =
            processos.iter().map(|p| (p.pid, p)).collect();
        let fisicos = modo_foco_win::nucleos_fisicos()
            .or_else(modo_foco_win::nucleos_logicos)
            .unwrap_or(1)
            .max(1);
        let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1).max(1);
        let mascara = mascara_fundo(nucleos_fundo, fisicos, logicos);
        let mut ajustaveis: BTreeSet<u32> = BTreeSet::new();
        for processo in &processos {
            if !pode_limitar(processo, &permitidos, &by_pid, meu_pid, pai_pid) {
                continue;
            }
            ajustaveis.insert(processo.pid);
            let dados = self.fundo_aplicado.entry(processo.pid).or_default();
            if quer_afinidade && dados.afinidade_original.is_none() {
                if let Some(original) = modo_foco_win::afinidade_atual(processo.pid) {
                    if original != 0
                        && modo_foco_win::definir_afinidade(processo.pid, mascara)
                    {
                        dados.afinidade_original = Some(original);
                        dados.mascara = Some(mascara);
                    }
                }
            } else if quer_afinidade && dados.mascara != Some(mascara) {
                if modo_foco_win::definir_afinidade(processo.pid, mascara) {
                    dados.mascara = Some(mascara);
                }
            } else if !quer_afinidade {
                if let Some(original) = dados.afinidade_original.take() {
                    modo_foco_win::definir_afinidade(processo.pid, original);
                    dados.mascara = None;
                }
            }
            if quer_disco && dados.disco_original.is_none() {
                if let Some(original) = modo_foco_win::prioridade_disco_atual(processo.pid) {
                    if modo_foco_win::definir_prioridade_disco(
                        processo.pid,
                        modo_foco_win::PRIORIDADE_DISCO_BAIXA,
                    ) {
                        dados.disco_original = Some(original);
                    }
                }
            } else if !quer_disco {
                if let Some(original) = dados.disco_original.take() {
                    modo_foco_win::definir_prioridade_disco(processo.pid, original);
                }
            }
        }
        // Quem saiu dos ajustáveis restaura (se ainda vive) e sai da lista.
        let aplicados: Vec<u32> = self.fundo_aplicado.keys().copied().collect();
        for pid in aplicados {
            if !ajustaveis.contains(&pid) {
                if let Some(dados) = self.fundo_aplicado.remove(&pid) {
                    if by_pid.contains_key(&pid) {
                        if let Some(original) = dados.afinidade_original {
                            modo_foco_win::definir_afinidade(pid, original);
                        }
                        if let Some(original) = dados.disco_original {
                            modo_foco_win::definir_prioridade_disco(pid, original);
                        }
                    }
                }
            }
        }
    }
}
