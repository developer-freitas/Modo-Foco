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
            .unwrap_or(true);
        let quer_disco = cfg
            .config
            .get("prioridade_disco_ligada")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if !quer_afinidade && !quer_disco {
            if !self.restaurar_fundo() && !self.fundo_restauracao_avisada {
                self.fundo_restauracao_avisada = true;
                self.enviar(EventoTrabalhador::Registro(
                    "Nem tudo do fundo voltou ao normal; o original ficou guardado e tento de novo.".to_string()));
            }
            return;
        }
        self.fundo_restauracao_avisada = false;
        let permitidos_base = cfg.permitidos.clone();
        let nucleos_fundo = cfg
            .config
            .get("afinidade_nucleos_fundo")
            .and_then(|v| v.as_i64())
            .unwrap_or(1);
        // Foto inválida não decide nem descarta originais.
        let Some((processos, janelas, meu_pid, pai_pid, pai_identidade)) =
            foto_processos_valida()
        else {
            return;
        };
        let grupos = modo_foco_core::groups::group_apps_com_pai(
            &processos, &janelas, meu_pid, pai_pid, pai_identidade.as_ref());
        let permitidos = expand_webview_allowed(&permitidos_base, &grupos);
        let by_pid: HashMap<u32, &ProcessoCore> =
            processos.iter().map(|p| (p.pid, p)).collect();
        let fisicos = modo_foco_win::nucleos_fisicos()
            .or_else(modo_foco_win::nucleos_logicos)
            .unwrap_or(1)
            .max(1);
        let logicos = modo_foco_win::nucleos_logicos().unwrap_or(1).max(1);
        let mascara = mascara_fundo(nucleos_fundo, fisicos, logicos);
        // Máscara 0 (1 núcleo físico): não aplicar afinidade do
        // fundo — sem erro, sem prender em núcleo errado, e o
        // disco continua conforme a configuração. Original já
        // guardado volta pelo ramo de desligado abaixo.
        let quer_afinidade = quer_afinidade && mascara != 0;
        let mut ajustaveis: BTreeSet<u32> = BTreeSet::new();
        for processo in &processos {
            // Etapa 18 autorizou teto de CPU e prioridade para
            // serviço de launcher, não afinidade/disco do fundo.
            if modo_foco_core::catalog::is_servico_launcher(&processo.lower)
                || !pode_limitar_com_pai(
                    processo, &permitidos, &by_pid, meu_pid, pai_pid, pai_identidade.as_ref()) {
                continue;
            }
            ajustaveis.insert(processo.pid);
            let identidade = processo.identidade();
            let dados = self.fundo_aplicado.entry(processo.pid).or_default();
            // Pid reusado por outro processo: originais antigos
            // não valem para ele.
            if dados.identidade.as_ref().is_some_and(|atual| !atual.mesma(&identidade)) {
                *dados = FundoAplicado::default();
            }
            dados.identidade = Some(identidade.clone());
            if quer_afinidade && dados.afinidade_original.is_none() {
                if let Some(original) = modo_foco_win::afinidade_atual(processo.pid) {
                    if original != 0
                        && modo_foco_win::definir_afinidade_identidade(processo.pid, mascara, &identidade.lower, &identidade.path, identidade.criado_em)
                    {
                        dados.afinidade_original = Some(original);
                        dados.mascara = Some(mascara);
                    }
                }
            } else if quer_afinidade
                && (dados.mascara != Some(mascara)
                    || precisa_reaplicar(modo_foco_win::afinidade_atual(processo.pid), mascara))
            {
                // Máscara nova ou aplicativo que reverteu a
                // afinidade por conta própria: reaplica a do fundo.
                if modo_foco_win::definir_afinidade_identidade(processo.pid, mascara, &identidade.lower, &identidade.path, identidade.criado_em) {
                    dados.mascara = Some(mascara);
                }
            } else if !quer_afinidade {
                if let Some(original) = dados.afinidade_original {
                    // Só solta o original se voltou de verdade.
                    if modo_foco_win::definir_afinidade_identidade(processo.pid, original, &identidade.lower, &identidade.path, identidade.criado_em) {
                        dados.afinidade_original = None;
                        dados.mascara = None;
                    }
                }
            }
            if quer_disco && dados.disco_original.is_none() {
                if let Some(original) = modo_foco_win::prioridade_disco_atual(processo.pid) {
                    if modo_foco_win::definir_prioridade_disco_identidade(
                        processo.pid,
                        modo_foco_win::PRIORIDADE_DISCO_BAIXA,
                        &identidade.lower,
                        &identidade.path,
                        identidade.criado_em,
                    ) {
                        dados.disco_original = Some(original);
                        dados.disco_aplicado =
                            Some(modo_foco_win::PRIORIDADE_DISCO_BAIXA);
                    }
                }
            } else if quer_disco
                && precisa_reaplicar(
                    modo_foco_win::prioridade_disco_atual(processo.pid),
                    modo_foco_win::PRIORIDADE_DISCO_BAIXA,
                )
            {
                if modo_foco_win::definir_prioridade_disco_identidade(
                    processo.pid,
                    modo_foco_win::PRIORIDADE_DISCO_BAIXA,
                    &identidade.lower,
                    &identidade.path,
                    identidade.criado_em,
                ) {
                    dados.disco_aplicado = Some(modo_foco_win::PRIORIDADE_DISCO_BAIXA);
                }
            } else if !quer_disco {
                if let Some(original) = dados.disco_original {
                    if modo_foco_win::definir_prioridade_disco_identidade(processo.pid, original, &identidade.lower, &identidade.path, identidade.criado_em) {
                        dados.disco_original = None;
                    }
                }
            }
        }
        // Quem saiu dos ajustáveis restaura (se ainda vive) e sai da lista.
        let aplicados: Vec<u32> = self.fundo_aplicado.keys().copied().collect();
        for pid in aplicados {
            if ajustaveis.contains(&pid) {
                continue;
            }
            let Some(dados) = self.fundo_aplicado.get(&pid) else { continue };
            let (Some(atual), Some(identidade)) =
                (by_pid.get(&pid), dados.identidade.clone())
            else {
                // Saiu de verdade: nada a restaurar.
                self.fundo_aplicado.remove(&pid);
                continue;
            };
            if !identidade.mesma(&atual.identidade()) {
                // Pid reusado fica intocado; original velho sai.
                self.fundo_aplicado.remove(&pid);
                continue;
            }
            let mut ok = true;
            if let Some(original) = dados.afinidade_original {
                ok &= modo_foco_win::definir_afinidade_identidade(pid, original, &identidade.lower, &identidade.path, identidade.criado_em);
            }
            if let Some(original) = dados.disco_original {
                ok &= modo_foco_win::definir_prioridade_disco_identidade(pid, original, &identidade.lower, &identidade.path, identidade.criado_em);
            }
            if ok {
                self.fundo_aplicado.remove(&pid);
            } else if !self.fundo_restauracao_avisada {
                // Original fica guardado para o próximo ciclo;
                // nada de dizer que voltou tudo.
                self.fundo_restauracao_avisada = true;
                self.enviar(EventoTrabalhador::Registro(
                    "Nem tudo do fundo voltou ao normal; o original ficou guardado e tento de novo.".to_string()));
            }
        }
    }
}

/// Reaplicar afinidade/disco do fundo quando o aplicativo
/// reverteu por conta própria: atual legível e diferente do
/// desejado. Ilegível não reaplica no escuro.
pub(crate) fn precisa_reaplicar<T: PartialEq>(atual: Option<T>, desejado: T) -> bool {
    atual.map(|atual| atual != desejado).unwrap_or(false)
}

#[cfg(test)]
mod testes_fundo {
    use super::*;

    #[test]
    fn mascara_zero_um_fisico_nao_aplica_afinidade() {
        // 1 núcleo físico: máscara 0 = não aplicar (o ciclo
        // trata como afinidade desligada e o disco segue).
        assert_eq!(mascara_fundo(1, 1, 16), 0);
        assert_ne!(mascara_fundo(1, 8, 16), 0);
    }

    #[test]
    fn fundo_reaplica_so_quando_diverge() {
        assert!(precisa_reaplicar(Some(0b1111usize), 0b0001usize));
        assert!(!precisa_reaplicar(Some(0b0001usize), 0b0001usize));
        assert!(!precisa_reaplicar(None::<usize>, 0b0001usize));
        assert!(precisa_reaplicar(Some(2i32), 1i32));
        assert!(!precisa_reaplicar(Some(1i32), 1i32));
    }
}
