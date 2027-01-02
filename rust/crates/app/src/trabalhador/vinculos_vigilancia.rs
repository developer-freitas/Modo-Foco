//! Ofertas de vínculo/jogo, vigilância, renascimento e prioridade periódica.

use super::*;

impl Trabalhador {

    /// Ofertas de vínculo/jogo (foco desligado) e desativar ao fechar
    /// o vinculado ao perfil em uso (foco ligado).
    pub(crate) fn ciclo_vinculos(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        // Foto inválida não decide oferta nem desativação.
        let Some((processos, _, _, _, _)) = foto_processos_valida() else {
            return;
        };
        let nomes: BTreeSet<String> = processos.iter().map(|p| p.lower.clone()).collect();
        if cfg.foco_ativo {
            if !cfg
                .config
                .get("restaurar_ao_fechar_jogo")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                // Opção desligada: visto velho não fica armado
                // para quando ela religar com outro alvo.
                self.vinculado_visto = false;
                self.vinculado_ausencias = 0;
            } else {
                let alvos = aplicativos_que_desativam(
                    &cfg.vinculos,
                    &cfg.perfil_em_uso,
                    cfg.aplicativo_sessao.as_deref(),
                );
                if alvos.is_empty() {
                    self.vinculado_visto = false;
                    self.vinculado_ausencias = 0;
                } else {
                    if alvos.iter().any(|a| nomes.contains(a)) {
                        self.vinculado_visto = true;
                        self.vinculado_ausencias = 0;
                    } else if self.vinculado_visto {
                        self.vinculado_ausencias += 1;
                        // Duas conferências de 4s sem o vinculado.
                        if self.vinculado_ausencias >= 2 {
                            self.vinculado_visto = false;
                            self.vinculado_ausencias = 0;
                            self.enviar(EventoTrabalhador::DesativarFoco(self.sessao_atual));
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

    /// Limpeza de fundo durante o foco: tudo que come RAM e não é
    /// necessário ao perfil sai. Superfície opcional (Widgets, feed,
    /// Game Assist, coautoria, Cross Device, Captura) e WebView2
    /// órfão ou de dono fora do perfil fecham sempre; aplicativo
    /// conhecido que voltou fecha acima da memória escolhida.
    /// Serviço, parte interna do Windows, antivírus, licença e
    /// desconhecido nunca são tocados. Quem renascer demais, a
    /// válvula desiste dele sem brigar.
    pub(crate) fn ciclo_vigilancia(&mut self) {
        let Some(cfg) = &self.cfg else {
            return;
        };
        if !cfg.foco_ativo {
            return;
        }
        let limite_mb = cfg
            .config
            .get("limitador_ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let permitidos = permitidos_vigilancia(cfg);
        let fechar_manual = fechar_manual_vigilancia(cfg);
        let protegidas_instancias = cfg.protegidos_instancias.clone();
        let Some((processos, _, _, pai_pid, pai_identidade)) = foto_processos_valida() else {
            return;
        };
        let mut alvos = modo_foco_core::limpeza::alvos_limpeza_fundo_com_pai(
            &processos,
            &permitidos,
            limite_mb,
            &self.desistidos_fechar,
            &fechar_manual,
            pai_pid,
            pai_identidade.as_ref(),
        );
        // Donos primeiro, WebView2 por último: WebView2 só fecha
        // de dono confirmado fechado nesta passada ou órfão.
        // Dono protegido, negado ou sobrevivente mantém o dele.
        ordenar_donos_primeiro(&mut alvos);
        let memoria_por_identidade: std::collections::HashMap<String, f64> = processos
            .iter()
            .map(|p| {
                (
                    p.identidade().chave(),
                    p.memory as f64 / (1024.0 * 1024.0),
                )
            })
            .collect();
        let mut donos_fechados: BTreeSet<String> = BTreeSet::new();
        for mut alvo in alvos {
            if !pode_fechar_alvo(&alvo.lower, &donos_fechados) {
                continue;
            }
            // Instância que abriu durante o diálogo não foi
            // confirmada: sai do alvo, as confirmadas fecham.
            alvo.identidades
                .retain(|id| !protegidas_instancias.contains(&id.chave()));
            alvo.pids = alvo.identidades.iter().map(|id| id.pid).collect();
            if alvo.identidades.is_empty() {
                continue;
            }
            // Registro com o MB de quem realmente fecha, recalculado
            // depois do filtro de instância protegida.
            alvo.memoria_mb = recalcular_mb(&alvo.identidades, &memoria_por_identidade);
            // Autorização separada da válvula: conhecido, aviso
            // forte e identificado marcado fecham agressivo;
            // desconhecido não fecha nem com válvula desligada.
            let decisao = self
                .valvula
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .conferir_fechamento(&alvo.lower, &fechar_manual);
            if let DecisaoFechamento::Negado(evento) = decisao {
                if let Some(evento) = evento {
                    let acao = evento.acao.clone();
                    self.enviar_valvula(evento);
                    if acao == "tudo" {
                        self.enviar(EventoTrabalhador::DesativarFoco(self.sessao_atual));
                        return;
                    }
                }
                continue;
            }
            let mut sobrou = false;
            for identidade in &alvo.identidades {
                let encerrou = modo_foco_win::encerrar_identidade(
                    identidade.pid,
                    &identidade.lower,
                    &identidade.path,
                    identidade.criado_em,
                );
                // Confere antes de registrar: acesso negado não
                // vira "fechado" nem renascimento.
                if sobrou_apos_encerrar(
                    encerrou,
                    modo_foco_win::conferir_identidade(
                        identidade.pid,
                        &identidade.lower,
                        &identidade.path,
                        identidade.criado_em,
                    ),
                ) {
                    sobrou = true;
                }
            }
            if sobrou {
                self.enviar(EventoTrabalhador::Registro(format!(
                    "Não consegui fechar {} para liberar memória; ele continua aberto.",
                    alvo.lower
                )));
                continue;
            }
            donos_fechados.insert(alvo.lower.clone());
            self.enviar(EventoTrabalhador::Registro(format!(
                "{} fechado para liberar memória ({:.0} MB; {}).",
                alvo.lower, alvo.memoria_mb, alvo.motivo
            )));
            let agora = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let evento = self
                .valvula
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .registrar_renascimento_com_chave(
                        &alvo.lower,
                        &modo_foco_core::valve::chave_desistido(&alvo.lower),
                        agora,
                    );
            if let Some(evento) = evento {
                if evento.acao == "desistir" {
                    // Desistir de fechar não desiste de limitar.
                    self.desistidos_fechar
                        .insert(modo_foco_core::valve::chave_desistido(&alvo.lower));
                }
                self.enviar_valvula(evento);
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
        // Nível removido do perfil durante o foco: devolve o
        // original de quem a sessão tinha alterado e não está
        // mais nos níveis (inclusive perfil inteiro excluído).
        let aplicadas: Vec<(String, (IdentidadeProcesso, PrioridadeProcesso))> = self
            .prioridade_aplicada
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (chave, (identidade, _aplicado)) in aplicadas {
            if niveis.contains_key(&identidade.lower) {
                continue;
            }
            let Some((_, original)) = self.prioridade_original.get(&chave).cloned() else {
                self.prioridade_aplicada.remove(&chave);
                continue;
            };
            let vivo = modo_foco_win::conferir_identidade(
                identidade.pid, &identidade.lower, &identidade.path, identidade.criado_em);
            if !vivo
                || modo_foco_win::definir_prioridade_processo_identidade(
                    identidade.pid, original, &identidade.lower,
                    &identidade.path, identidade.criado_em)
            {
                self.prioridade_original.remove(&chave);
                self.prioridade_aplicada.remove(&chave);
            }
            // Recusou: original e aplicada ficam para tentar de novo.
        }
        if niveis.is_empty() {
            return;
        }
        let Some((processos, _, _, _, _)) = foto_processos_valida() else {
            return;
        };
        // pids_prioridade já exclui essencial por sinais (serviço,
        // sessão 0, sistema, pasta do Windows, identidade fraca);
        // aqui guarda o original antes da primeira alteração e
        // revalida a identidade na reaplicação.
        for (identidade, nivel) in
            modo_foco_core::prateleiras::pids_prioridade(&processos, &niveis)
        {
            if let Some(classe) = priority_level(&nivel) {
                if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                    let chave = identidade.chave();
                    if !self.prioridade_original.contains_key(&chave) {
                        let lido = modo_foco_win::prioridade_processo_atual(identidade.pid);
                        if !pode_aplicar_prioridade(false, lido.is_some()) {
                            // Original ilegível: não aplica, senão
                            // não há o que devolver ao desativar.
                            continue;
                        }
                        if let Some(original) = lido {
                            self.prioridade_original
                                .insert(chave.clone(), (identidade.clone(), original));
                        }
                    }
                    if modo_foco_win::definir_prioridade_processo_identidade(
                        identidade.pid,
                        prioridade,
                        &identidade.lower,
                        &identidade.path,
                        identidade.criado_em,
                    ) {
                        self.prioridade_aplicada
                            .insert(chave, (identidade.clone(), prioridade));
                    }
                }
            }
        }
    }

}


/// Só registra fechado quem encerrou ou já não está vivo.
pub(crate) fn sobrou_apos_encerrar(encerrou: bool, ainda_vivo: bool) -> bool {
    !encerrou && ainda_vivo
}

/// Prioridade só aplica com original conhecido ou legível.
pub(crate) fn pode_aplicar_prioridade(original_conhecido: bool, original_legivel: bool) -> bool {
    original_conhecido || original_legivel
}

/// Negado/desmarcado na sessão é protegido: entra nos permitidos
/// da vigilância e sai do fechar_manual dela.
pub(crate) fn permitidos_vigilancia(cfg: &ConfigTrabalhador) -> BTreeSet<String> {
    let mut permitidos = cfg.permitidos.clone();
    permitidos.extend(cfg.protegidos_sessao.iter().cloned());
    permitidos
}

pub(crate) fn fechar_manual_vigilancia(cfg: &ConfigTrabalhador) -> BTreeSet<String> {
    cfg.fechar_manual
        .difference(&cfg.protegidos_sessao)
        .cloned()
        .collect()
}

/// Dono de um alvo WebView2: `webview2:dono.exe` (com dono) ou
/// `webview2-orfa:dono.exe` (órfão). Outro alvo, `None`.
pub(crate) fn dono_webview_alvo(lower: &str) -> Option<(String, bool)> {
    if let Some(dono) = lower.strip_prefix("webview2-orfa:") {
        return Some((dono.to_string(), true));
    }
    lower
        .strip_prefix("webview2:")
        .map(|dono| (dono.to_string(), false))
}

/// WebView2 com dono só fecha se o dono foi confirmado fechado
/// nesta passada; órfão fecha sozinho; dono protegido, negado
/// pela válvula ou sobrevivente mantém o WebView2 dele.
pub(crate) fn pode_fechar_alvo(lower: &str, donos_fechados: &BTreeSet<String>) -> bool {
    match dono_webview_alvo(lower) {
        None => true,
        Some((_, true)) => true,
        Some((dono, false)) => donos_fechados.contains(&dono),
    }
}

/// Donos antes de WebView2, estável dentro de cada grupo (a
/// ordem por memória do core fica dentro de donos e de WebView2).
pub(crate) fn ordenar_donos_primeiro(
    alvos: &mut [modo_foco_core::limpeza::AlvoLimpeza],
) {
    alvos.sort_by_key(|alvo| dono_webview_alvo(&alvo.lower).is_some());
}

/// MB de quem realmente fecha, depois de filtrar instância
/// protegida: o registro não conta memória de quem ficou.
pub(crate) fn recalcular_mb(
    identidades: &[IdentidadeProcesso],
    memoria_por_identidade: &std::collections::HashMap<String, f64>,
) -> f64 {
    identidades
        .iter()
        .map(|id| memoria_por_identidade.get(&id.chave()).copied().unwrap_or(0.0))
        .sum()
}

#[cfg(test)]
mod testes_vigilancia {
    use super::*;

    fn alvo(lower: &str) -> modo_foco_core::limpeza::AlvoLimpeza {
        modo_foco_core::limpeza::AlvoLimpeza {
            lower: lower.to_string(),
            pids: Vec::new(),
            identidades: Vec::new(),
            memoria_mb: 0.0,
            motivo: "teste",
        }
    }

    #[test]
    fn webview_so_de_dono_confirmado_fechado_ou_orfao() {
        let mut alvos = vec![
            alvo("webview2:discord.exe"),
            alvo("discord.exe"),
            alvo("webview2-orfa:teams.exe"),
            alvo("chrome.exe"),
        ];
        ordenar_donos_primeiro(&mut alvos);
        let ordem: Vec<&str> = alvos.iter().map(|a| a.lower.as_str()).collect();
        assert_eq!(
            ordem,
            ["discord.exe", "chrome.exe", "webview2:discord.exe", "webview2-orfa:teams.exe"]
        );
        // Dono ainda não fechado (protegido/sobrevivente): não fecha.
        assert!(!pode_fechar_alvo("webview2:discord.exe", &BTreeSet::new()));
        let fechados: BTreeSet<String> = ["discord.exe".to_string()].into_iter().collect();
        assert!(pode_fechar_alvo("webview2:discord.exe", &fechados));
        assert!(pode_fechar_alvo("webview2-orfa:teams.exe", &BTreeSet::new()));
        assert!(pode_fechar_alvo("chrome.exe", &BTreeSet::new()));
        // MB recalculado só de quem fecha.
        let id = |pid: u32| IdentidadeProcesso {
            pid,
            lower: "discord.exe".to_string(),
            path: "C:\\Apps\\discord.exe".to_string(),
            criado_em: Some(100 + pid as u64),
        };
        let mapa: std::collections::HashMap<String, f64> =
            [(id(1).chave(), 300.0), (id(2).chave(), 200.0)].into_iter().collect();
        assert_eq!(recalcular_mb(&[id(1)], &mapa), 300.0);
        assert_eq!(recalcular_mb(&[id(1), id(2)], &mapa), 500.0);
    }
}
