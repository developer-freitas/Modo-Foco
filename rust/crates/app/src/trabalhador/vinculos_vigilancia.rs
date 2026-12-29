//! Ofertas de vínculo/jogo, vigilância, renascimento e prioridade periódica.

use super::*;

impl Trabalhador {

    /// Ofertas de vínculo/jogo (foco desligado) e desativar ao fechar
    /// o vinculado ao perfil em uso (foco ligado).
    pub(crate) fn ciclo_vinculos(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let (processos, _, _, _) = foto_processos();
        let nomes: BTreeSet<String> = processos.iter().map(|p| p.lower.clone()).collect();
        if cfg.foco_ativo {
            if cfg
                .config
                .get("restaurar_ao_fechar_jogo")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                let alvos = aplicativos_que_desativam(
                    &cfg.vinculos,
                    &cfg.perfil_em_uso,
                    cfg.aplicativo_sessao.as_deref(),
                );
                if !alvos.is_empty() {
                    if alvos.iter().any(|a| nomes.contains(a)) {
                        self.vinculado_visto = true;
                        self.vinculado_ausencias = 0;
                    } else if self.vinculado_visto {
                        self.vinculado_ausencias += 1;
                        // Duas conferências de 4s sem o vinculado.
                        if self.vinculado_ausencias >= 2 {
                            self.vinculado_visto = false;
                            self.vinculado_ausencias = 0;
                            self.enviar(EventoTrabalhador::DesativarFoco);
                        }
                    }
                }
            }
            self.foto_anterior = Some(nomes);
            self.jogos_anteriores = Some(jogos_rodando(&processos));
            return;
        }
        // Foco desligado: oferece perfil quando vinculado abre.
        let abertos = vinculos_abertos(self.foto_anterior.as_ref(), &nomes, &cfg.vinculos);
        let mut ofertados: BTreeSet<String> = BTreeSet::new();
        for (exe, perfil) in abertos {
            ofertados.insert(exe.clone());
            let prioridade = prioridades_do_perfil(&cfg.dados_prioridade, &perfil)
                .into_iter()
                .next();
            self.enviar(EventoTrabalhador::Oferta(Oferta {
                aplicativo: exe,
                perfil,
                prioridade,
                jogo: false,
            }));
        }
        // Jogo conhecido abrindo: oferta separada, sem duplicar vínculo.
        if cfg
            .config
            .get("ativar_ao_abrir_jogo")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let jogos = jogos_rodando(&processos);
            if let Some(anteriores) = &self.jogos_anteriores {
                for jogo in jogos.difference(anteriores) {
                    if ofertados.contains(jogo) {
                        continue;
                    }
                    let perfil = cfg
                        .config
                        .get("perfil_foco_selecionado")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    if !perfil.is_empty() {
                        let prioridade =
                            prioridades_do_perfil(&cfg.dados_prioridade, &perfil)
                                .into_iter()
                                .next();
                        self.enviar(EventoTrabalhador::Oferta(Oferta {
                            aplicativo: jogo.clone(),
                            perfil,
                            prioridade,
                            jogo: true,
                        }));
                    }
                }
            }
            self.jogos_anteriores = Some(jogos);
        } else {
            self.jogos_anteriores = Some(jogos_rodando(&processos));
        }
        self.foto_anterior = Some(nomes);
    }

    /// Fecha de novo quem voltar fora do perfil acima da memória
    /// escolhida. Desligado (0) = ninguém fecha de novo. Só lista
    /// fechada; WebView2 só órfão.
    pub(crate) fn ciclo_vigilancia(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let limite_mb = cfg
            .config
            .get("limitador_ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if limite_mb <= 0.0 {
            return;
        }
        let permitidos = cfg.permitidos.clone();
        let (processos, _, _, _) = foto_processos();
        let mut memoria: HashMap<String, f64> = HashMap::new();
        let mut pids: HashMap<String, Vec<u32>> = HashMap::new();
        for processo in &processos {
            if is_closeable_name(&processo.lower) && !permitidos.contains(&processo.lower) {
                *memoria.entry(processo.lower.clone()).or_insert(0.0) +=
                    processo.memory as f64 / (1024.0 * 1024.0);
                pids.entry(processo.lower.clone())
                    .or_default()
                    .push(processo.pid);
            }
        }
        for (lower, lista) in pids {
            if !over_ram_limit(memoria[&lower], limite_mb) {
                continue;
            }
            if let Some(evento) = self.valvula.conferir_fechamento(&lower) {
                let acao = evento.acao.clone();
                self.enviar(EventoTrabalhador::Valvula(evento));
                if acao == "tudo" {
                    self.enviar(EventoTrabalhador::DesativarFoco);
                    return;
                }
                continue;
            }
            for pid in lista {
                modo_foco_win::encerrar(pid);
            }
            self.enviar(EventoTrabalhador::Registro(format!(
                "{lower} voltou acima de {limite_mb:.0} MB e foi fechado de novo."
            )));
        }
        let vivos: BTreeSet<String> = processos.iter().map(|p| p.lower.clone()).collect();
        for grupo in webview_groups(&processos) {
            if !grupo.orphan || vivos.contains(&grupo.owner) {
                continue;
            }
            let memoria_mb = grupo.memory as f64 / (1024.0 * 1024.0);
            if !over_ram_limit(memoria_mb, limite_mb) {
                continue;
            }
            for pid in &grupo.pids {
                modo_foco_win::encerrar(*pid);
            }
        }
    }

    /// Prioridade do perfil reaplicada a cada 30s, só durante o foco.
    pub(crate) fn ciclo_prioridade(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        let niveis = niveis_da_sessao(
            &cfg.dados_prioridade,
            &cfg.perfil_em_uso,
            &cfg.prioridade_sessao,
        );
        if niveis.is_empty() {
            return;
        }
        let (processos, _, _, _) = foto_processos();
        for processo in &processos {
            if let Some(nivel) = niveis.get(&processo.lower) {
                if let Some(classe) = priority_level(nivel) {
                    if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                        modo_foco_win::definir_prioridade_processo(processo.pid, prioridade);
                    }
                }
            }
        }
    }

}
