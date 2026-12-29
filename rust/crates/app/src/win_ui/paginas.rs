//! Desenho das sete abas, sem regra de produto.

use super::*;

impl<'a> Construtor<'a> {
    pub(crate) fn pagina_foco(&mut self) {
        let nomes = self.janela.ponte.nomes_perfis();
        let perfil_atual = self.janela.ponte.perfil_atual.clone();
        let vinculos = self.janela.ponte.vinculos.clone();
        let foco_ativo = self.janela.ponte.foco_ativo;
        let perfil_em_uso = self.janela.ponte.perfil_em_uso.clone();
        let exibicao = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_FOCO);
        let exibidos: Vec<String> = exibicao.keys().cloned().collect();
        let selecionado = exibicao
            .iter()
            .position(|(_, completo)| completo == &perfil_atual)
            .unwrap_or(0);
        self.titulo("Foco");
        self.rotulo_em("Perfil:", self.x, self.px(60));
        self.combo_em(ID_PERFIL_FOCO, &exibidos, selecionado, self.x + self.px(62), 300);
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Salvar perfil", ID_SALVAR_PERFIL, 130),
            ("Novo perfil", ID_NOVO_PERFIL, 120),
            ("Excluir perfil", ID_EXCLUIR_PERFIL, 140),
        ]);
        self.linha_botoes(&[
            ("Exportar perfil", ID_EXPORTAR, 150),
            ("Importar perfil", ID_IMPORTAR, 150),
        ]);
        self.explicacao("foco_compartilhar");
        // Vínculo de processo.
        self.rotulo_em("Quando abrir:", self.x, self.px(110));
        let texto_vinculo = self
            .janela
            .campos
            .get(&ID_VINCULO_TEXTO)
            .cloned()
            .unwrap_or_default();
        self.edit_em(ID_VINCULO_TEXTO, &texto_vinculo, self.x + self.px(112), 170);
        self.y += self.px(34);
        self.rotulo_em("oferecer o perfil:", self.x, self.px(140));
        let exibicao_vinculo = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_VINCULO);
        let exibidos_vinculo: Vec<String> = exibicao_vinculo.keys().cloned().collect();
        let selecionado_vinculo = exibicao_vinculo
            .iter()
            .position(|(_, completo)| completo == &perfil_atual)
            .unwrap_or(0);
        self.combo_em(
            ID_VINCULO_PERFIL,
            &exibidos_vinculo,
            selecionado_vinculo,
            self.x + self.px(142),
            260,
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Vincular", ID_VINCULAR, 110),
            ("Remover vínculo", ID_REMOVER_VINCULO, 160),
        ]);
        if vinculos.is_empty() {
            self.rotulo("Nenhum aplicativo vinculado ainda.");
        } else {
            let linhas: Vec<String> = vinculos
                .iter()
                .map(|(exe, perfil)| format!("{exe}  →  {perfil}"))
                .collect();
            self.rotulo(&linhas.join("\n"));
        }
        self.explicacao("foco_vinculo_processo");
        self.explicacao("foco_pode_rodar");
        // Lista de aplicativos conhecidos rodando.
        let aplicativos = self.janela.ponte.listar_aplicativos();
        self.janela.assinatura_foco = aplicativos
            .iter()
            .map(|a| a.lower.clone())
            .collect::<Vec<_>>()
            .join("|");
        self.janela.linhas_foco.clear();
        if aplicativos.is_empty() {
            self.rotulo("Nenhum aplicativo conhecido rodando agora.");
        }
        for aplicativo in &aplicativos {
            let id = ID_LINHA_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, aplicativo.lower.clone());
            let texto = texto_linha_foco(aplicativo);
            let altura = self.px(24);
            let hwnd = self.criar(
                "BUTTON",
                &texto,
                BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
                self.x + self.px(28),
                self.y,
                self.largura - self.px(28),
                altura,
                id,
                self.janela.fonte_normal,
            );
            definir_marcado(hwnd, aplicativo.marcado || aplicativo.travado);
            // SAFETY: ajudante travado não desmarca sozinho.
            unsafe {
                let _ = EnableWindow(hwnd, !aplicativo.travado);
            }
            self.janela
                .linhas_foco
                .push((aplicativo.lower.clone(), hwnd));
            if !aplicativo.filhos.is_empty() {
                let id_seta = ID_SETINHA_BASE + self.janela.mapa_ids[self.aba].len() as i32;
                self.janela.mapa_ids[self.aba]
                    .insert(id_seta, aplicativo.lower.clone());
                let aberta = self.janela.filhos_abertos.contains(&aplicativo.lower);
                self.criar(
                    "BUTTON",
                    setinha_explicacao(aberta),
                    BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                    self.x,
                    self.y,
                    self.px(24),
                    altura,
                    id_seta,
                    self.janela.fonte_normal,
                );
            }
            self.y += altura + self.px(2);
            if self.janela.filhos_abertos.contains(&aplicativo.lower) {
                for filho in &aplicativo.filhos {
                    let x_antigo = self.x;
                    self.x += self.px(46);
                    self.rotulo(filho);
                    self.x = x_antigo;
                }
            }
        }
        self.espaco(6);
        let ram = self.janela.ponte
            .ram_status()
            .map(|r| {
                format!(
                    "Memória: {:.1} GB usados de {:.1} GB ({:.1} GB livres)",
                    r.usado_gb, r.total_gb, r.livre_gb
                )
            })
            .unwrap_or_else(|| "Memória: não consegui ler agora.".to_string());
        self.rotulo(&ram);
        // Botão grande ATIVAR/DESATIVAR.
        let altura_botao = self.px(52);
        let texto_botao = if foco_ativo {
            "DESATIVAR FOCO"
        } else {
            "ATIVAR FOCO"
        };
        self.criar(
            "BUTTON",
            texto_botao,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            altura_botao,
            ID_TOGGLE,
            self.janela.fonte_botao_grande,
        );
        self.y += altura_botao + self.px(8);
        let estado = if foco_ativo {
            format!("Foco ativo com o perfil \"{}\".", perfil_em_uso)
        } else {
            "Foco desativado.".to_string()
        };
        self.rotulo(&estado);
        self.lista(ID_REGISTRO, 150);
    }

    pub(crate) fn pagina_prioridade(&mut self) {
        let nomes = self.janela.ponte.nomes_prioridade();
        let ligadas = self.janela.ponte.ligacoes_prioridade();
        let nomes_foco = self.janela.ponte.nomes_perfis();
        let exibicao = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_PRIORIDADE);
        let exibidos: Vec<String> = exibicao.keys().cloned().collect();
        let selecionada = self.janela.ponte.prioridade_selecionada();
        let selecionado = exibicao
            .iter()
            .position(|(_, completo)| completo == &selecionada)
            .unwrap_or(0);
        self.titulo("Prioridade");
        self.rotulo_em("Perfil:", self.x, self.px(60));
        self.combo_em(
            ID_PERFIL_PRIORIDADE,
            &exibidos,
            selecionado,
            self.x + self.px(62),
            300,
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Salvar perfil", ID_SALVAR_PRIORIDADE, 130),
            ("Novo perfil", ID_NOVA_PRIORIDADE, 120),
            ("Excluir perfil", ID_EXCLUIR_PRIORIDADE, 140),
        ]);
        self.linha_botoes(&[
            ("Exportar perfil", ID_EXPORTAR, 150),
            ("Importar perfil", ID_IMPORTAR, 150),
        ]);
        self.explicacao("prioridade_compartilhar");
        self.explicacao("prioridade_aplicativos");
        let aplicativos = self.janela.ponte.listar_aplicativos();
        self.janela.assinatura_prioridade = aplicativos
            .iter()
            .map(|a| a.lower.clone())
            .collect::<Vec<_>>()
            .join("|");
        self.janela.linhas_prioridade.clear();
        if aplicativos.is_empty() {
            self.rotulo("Nenhum aplicativo conhecido rodando agora.");
        }
        let niveis: Vec<String> = PRIORITY_LEVELS.iter().map(|(n, _)| n.to_string()).collect();
        for aplicativo in &aplicativos {
            let id = ID_LINHA_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, aplicativo.lower.clone());
            let altura = self.px(28);
            let hwnd = self.criar(
                "BUTTON",
                &format!("{} — {:.0} MB", aplicativo.nome, aplicativo.memoria_mb),
                BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
                self.x,
                self.y,
                self.largura - self.px(210),
                altura,
                id,
                self.janela.fonte_normal,
            );
            let nivel_atual = self
                .janela
                .prioridade_marcados
                .get(&aplicativo.lower)
                .cloned();
            definir_marcado(hwnd, nivel_atual.is_some());
            let id_nivel = ID_NIVEL_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba]
                .insert(id_nivel, aplicativo.lower.clone());
            let indice_nivel = nivel_atual
                .as_ref()
                .and_then(|n| niveis.iter().position(|x| x == n))
                .unwrap_or(3); // Normal
            let combo = self.combo_em(
                id_nivel,
                &niveis,
                indice_nivel,
                self.x + self.largura - self.px(200),
                200,
            );
            self.janela
                .linhas_prioridade
                .push((aplicativo.lower.clone(), hwnd, combo));
            self.y += altura + self.px(4);
        }
        self.botao("Aplicar prioridade agora", ID_APLICAR_PRIORIDADE, 230);
        self.explicacao("prioridade_perfis_ligados");
        self.rotulo("Ligar este perfil de prioridade aos perfis de foco:");
        for nome in nomes_foco {
            let id = ID_LIGACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, nome.clone());
            self.caixa(&nome, id, ligadas.contains(&nome));
        }
    }

    pub(crate) fn pagina_limitador(&mut self) {
        let limitador_ligado = self.janela.ponte.limitador_ligado();
        let (opcao, teto, personalizado) = self.janela.ponte.teto_limitador();
        let nucleos_fisicos = self.janela.ponte.nucleos_fisicos();
        let espera = self.janela.ponte.espera_limitador();
        let afinidade = self.janela.ponte.afinidade_ligada();
        let opcoes_fundo = self.janela.ponte.opcoes_nucleos_fundo();
        let nucleos_fundo = self.janela.ponte.nucleos_fundo();
        let disco = self.janela.ponte.disco_ligado();
        self.titulo("Limitador de CPU");
        self.explicacao("cpu_como_trabalha");
        self.explicacao("cpu_desligado_padrao");
        self.caixa(
            "Ligar o limitador de CPU durante o foco",
            ID_LIMITADOR_LIGADO,
            limitador_ligado,
        );
        self.explicacao("cpu_limite_aplicativo");
        self.radio("Meio núcleo", ID_OPCAO_MEIO, opcao == "Meio núcleo", true);
        self.radio("Um núcleo", ID_OPCAO_UM, opcao == "Um núcleo", false);
        self.radio("Dois núcleos", ID_OPCAO_DOIS, opcao == "Dois núcleos", false);
        self.radio(
            "Personalizado (porcentagem do processador)",
            ID_OPCAO_PERSONALIZADO,
            opcao == "Personalizado",
            false,
        );
        let texto_personalizado = self
            .janela
            .campos
            .get(&ID_PERSONALIZADO_TEXTO)
            .cloned()
            .unwrap_or_else(|| formatar_percent(personalizado).trim_end_matches('%').to_string());
        self.rotulo_em("Porcentagem:", self.x, self.px(110));
        self.edit_em(
            ID_PERSONALIZADO_TEXTO,
            &texto_personalizado,
            self.x + self.px(112),
            90,
        );
        self.y += self.px(34);
        self.explicacao("cpu_quanto_nesta_maquina");
        self.rotulo(&format!(
            "Nesta máquina ({} núcleos físicos): o limite escolhido é {}.",
            nucleos_fisicos,
            formatar_percent(teto)
        ));
        self.explicacao("cpu_ajuste_media");
        self.rotulo(&texto_compensacao_teto(teto));
        self.explicacao("cpu_esperar");
        self.rotulo_em("Esperar antes de limitar (segundos):", self.x, self.px(280));
        let texto_espera = self
            .janela
            .campos
            .get(&ID_ESPERA_TEXTO)
            .cloned()
            .unwrap_or_else(|| espera.to_string());
        self.edit_em(ID_ESPERA_TEXTO, &texto_espera, self.x + self.px(282), 70);
        self.y += self.px(34);
        self.explicacao("cpu_afinidade");
        self.caixa(
            "Mandar o fundo para poucos núcleos",
            ID_AFINIDADE,
            afinidade,
        );
        self.rotulo_em("Núcleos para o fundo:", self.x, self.px(180));
        let opcoes: Vec<String> = opcoes_fundo
            .iter()
            .map(|n| n.to_string())
            .collect();
        let selecionado = opcoes
            .iter()
            .position(|n| n == &nucleos_fundo.to_string())
            .unwrap_or(0);
        self.combo_em(ID_NUCLEOS_FUNDO, &opcoes, selecionado, self.x + self.px(182), 90);
        self.y += self.px(34);
        self.explicacao("cpu_prioridade_disco");
        self.caixa(
            "Baixar a prioridade de disco do fundo",
            ID_DISCO,
            disco,
        );
        self.rotulo("Limitados nesta ativação do foco:");
        self.lista(ID_LIMITADOS, 180);
    }

    pub(crate) fn pagina_valvula(&mut self) {
        let valvula_ligada = self.janela.ponte.valvula_ligada();
        let valvula_limite = self.janela.ponte.valvula_limite_cpu();
        self.titulo("Válvula de escape");
        self.explicacao("valvula_como_trabalha");
        self.caixa(
            "Válvula de escape ligada (recomendado)",
            ID_VALVULA_LIGADA,
            valvula_ligada,
        );
        if !valvula_ligada {
            self.rotulo(
                "Desligada por você: nenhuma proteção da válvula age. \
                 O resto do Modo Foco continua igual.",
            );
        }
        self.explicacao("valvula_erro_interno");
        self.explicacao("valvula_renascendo");
        self.explicacao("valvula_windows_recusando");
        self.explicacao("valvula_cpu_propria");
        self.rotulo_em("Limite do próprio Modo Foco (%):", self.x, self.px(260));
        let texto_limite = self
            .janela
            .campos
            .get(&ID_VALVULA_LIMITE)
            .cloned()
            .unwrap_or_else(|| formatar_percent(valvula_limite).trim_end_matches('%').to_string());
        self.edit_em(ID_VALVULA_LIMITE, &texto_limite, self.x + self.px(262), 80);
        self.y += self.px(34);
        self.botao("Salvar válvula", ID_VALVULA_SALVAR, 150);
        self.explicacao("valvula_fechamento_fora");
        self.explicacao("valvula_registro");
        self.rotulo("Registro da válvula:");
        self.lista(ID_VALVULA_REGISTRO, 200);
    }

    pub(crate) fn pagina_configuracoes(&mut self) {
        let cfg_reabrir = self.janela.ponte.config_bool("reabrir_fechadas", true);
        let cfg_fechar = self
            .janela
            .ponte
            .config_bool("restaurar_ao_fechar_jogo", false);
        let cfg_jogo = self.janela.ponte.config_bool("ativar_ao_abrir_jogo", false);
        let cfg_atualizacao = self
            .janela
            .ponte
            .config_bool("perguntar_atualizacao_aberto", true);
        let cfg_intervalo = update_interval_minutes(&self.janela.ponte.config).to_string();
        let cfg_ram = self
            .janela
            .ponte
            .config
            .get("limitador_ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let (minimizar_ocultos, fechar_ocultos) = self.janela.ponte.comportamento_janela();
        self.titulo("Configurações");
        self.explicacao("config_reabrir");
        self.caixa(
            "Reabrir aplicações fechadas ao desativar",
            ID_CFG_REABRIR,
            cfg_reabrir,
        );
        self.explicacao("config_aplicativo_fechar");
        self.caixa(
            "Desativar o foco sozinho quando o aplicativo vinculado fechar",
            ID_CFG_FECHAR_VINCULADO,
            cfg_fechar,
        );
        self.explicacao("config_jogo_abrir");
        self.caixa(
            "Oferecer ativar quando um jogo conhecido abrir",
            ID_CFG_JOGO_ABRIR,
            cfg_jogo,
        );
        self.explicacao("config_atualizacao");
        self.caixa(
            "Perguntar de atualização também com o aplicativo aberto",
            ID_CFG_ATUALIZACAO_ABERTO,
            cfg_atualizacao,
        );
        self.rotulo_em("Perguntar a cada (minutos):", self.x, self.px(220));
        let intervalos: Vec<String> = UPDATE_INTERVALS.iter().map(|n| n.to_string()).collect();
        let atual = cfg_intervalo;
        let selecionado = intervalos.iter().position(|n| n == &atual).unwrap_or(3);
        self.combo_em(ID_CFG_INTERVALO, &intervalos, selecionado, self.x + self.px(222), 90);
        self.y += self.px(34);
        self.explicacao("config_memoria_voltar");
        self.rotulo_em("Fechar quem voltar com mais de (MB, 0 desliga):", self.x, self.px(340));
        let ram_atual = cfg_ram;
        let texto_ram = self
            .janela
            .campos
            .get(&ID_CFG_RAM_VOLTAR)
            .cloned()
            .unwrap_or_else(|| format!("{ram_atual:.0}"));
        self.edit_em(ID_CFG_RAM_VOLTAR, &texto_ram, self.x + self.px(342), 80);
        self.y += self.px(34);
        self.botao("Salvar memória de quem voltar", ID_CFG_RAM_SALVAR, 280);
        self.explicacao("config_icones_ocultos");
        self.caixa(
            "Minimizar para os ícones ocultos",
            ID_CFG_MINIMIZAR_OCULTOS,
            minimizar_ocultos,
        );
        self.caixa(
            "Fechar no X vai para os ícones ocultos (continua rodando)",
            ID_CFG_FECHAR_OCULTOS,
            fechar_ocultos,
        );
        self.explicacao("config_assistente");
        self.botao("Reabrir o assistente inicial", ID_CFG_ASSISTENTE, 280);
        self.explicacao("config_copias_antigas");
        self.botao("Limpar cópias antigas da pasta", ID_CFG_COPIAS, 300);
        self.explicacao("config_limpar_dados");
        self.botao("Limpar perfis e configurações", ID_CFG_LIMPAR, 300);
        self.explicacao("config_desinstalar");
        self.botao("Desinstalar o Modo Foco", ID_CFG_DESINSTALAR, 260);
        self.rotulo(&format!("Modo Foco v{VERSAO}"));
    }

    pub(crate) fn pagina_novidades(&mut self) {
        self.titulo("Novidades");
        self.rotulo(
            "O que mudou nas últimas versões. Clique na setinha da versão \
             para ver os assuntos, e na setinha do assunto para ler.",
        );
        for (versao, assuntos) in NOVIDADES.iter().take(3) {
            let chave_versao = format!("nov:{versao}");
            let aberta = self.janela.novidades_abertas.contains(&chave_versao);
            let id = ID_EXPLICACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, chave_versao);
            let altura = self.px(28);
            self.criar(
                "BUTTON",
                &format!("{} {versao}", setinha_explicacao(aberta)),
                BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                self.x,
                self.y,
                self.largura.min(self.px(420)),
                altura,
                id,
                self.janela.fonte_negrito,
            );
            self.y += altura + self.px(2);
            if aberta {
                for (indice, (titulo, texto)) in assuntos.iter().enumerate() {
                    let chave = format!("nov:{versao}:{indice}");
                    let aberta_assunto = self.janela.novidades_abertas.contains(&chave);
                    let id_assunto = ID_EXPLICACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
                    self.janela.mapa_ids[self.aba].insert(id_assunto, chave);
                    let altura_assunto = self.px(24);
                    self.criar(
                        "BUTTON",
                        &format!("{} {titulo}", setinha_explicacao(aberta_assunto)),
                        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                        self.x + self.px(18),
                        self.y,
                        (self.largura - self.px(18)).min(self.px(460)),
                        altura_assunto,
                        id_assunto,
                        self.janela.fonte_normal,
                    );
                    self.y += altura_assunto + self.px(2);
                    if aberta_assunto {
                        let x_antigo = self.x;
                        let largura_antiga = self.largura;
                        self.x += self.px(36);
                        self.largura -= self.px(36);
                        self.rotulo(texto);
                        self.x = x_antigo;
                        self.largura = largura_antiga;
                    }
                }
            }
        }
        self.espaco(8);
        self.rotulo("Versões mais antigas e download direto ficam no site:");
        self.botao("Abrir o site do Modo Foco", ID_SITE, 260);
    }

    pub(crate) fn pagina_ajuda(&mut self) {
        self.titulo("Ajuda");
        let altura = self.px(1100);
        let hwnd = self.criar(
            "EDIT",
            &AJUDA.replace('\n', "\r\n"),
            ES_LEFT as u32 | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_WANTRETURN as u32 | WS_BORDER.0 | WS_VSCROLL.0,
            self.x,
            self.y,
            self.largura,
            altura,
            -1,
            self.janela.fonte_normal,
        );
        let _ = hwnd;
        self.y += altura + self.px(8);
    }
}

pub(crate) fn texto_linha_foco(aplicativo: &crate::ponte::LinhaAplicativo) -> String {
    if aplicativo.travado {
        format!(
            "{} — {:.0} MB (ajudante, vai junto)",
            aplicativo.nome, aplicativo.memoria_mb
        )
    } else {
        format!("{} — {:.0} MB", aplicativo.nome, aplicativo.memoria_mb)
    }
}
