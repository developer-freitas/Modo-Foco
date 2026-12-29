//! Desenho das sete abas em cartões #161b22 seguindo o protótipo React aprovado,
//! conectado 1:1 ao motor real (`EstadoPonte`). Zero sobreposição e zero texto cortado.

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

        // Cartão 1 — Perfis
        self.abrir_secao();
        self.titulo_secao("Foco");
        let larg_rot = self.largura_rotulo("Perfil:");
        self.rotulo_em("Perfil:", self.x, self.y, larg_rot);
        self.combo_em(
            ID_PERFIL_FOCO,
            &exibidos,
            selecionado,
            self.x + larg_rot + self.px(8),
            self.y,
            self.px(320),
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Salvar perfil", ID_SALVAR_PERFIL, EstiloDesenho::Primario),
            (
                "Novo perfil",
                ID_NOVO_PERFIL,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
            ("Excluir perfil", ID_EXCLUIR_PERFIL, EstiloDesenho::PerigoSuave),
        ]);
        self.linha_botoes(&[
            (
                "Exportar perfil",
                ID_EXPORTAR,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
            (
                "Importar perfil",
                ID_IMPORTAR,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
        ]);
        self.explicacao("foco_compartilhar");
        self.fechar_secao();

        // Cartão 2 — Vínculo com aplicativo
        self.abrir_secao();
        self.subtitulo_secao("Vínculo com aplicativo");
        let larg_abrir = self.largura_rotulo("Quando abrir:");
        self.rotulo_em("Quando abrir:", self.x, self.y, larg_abrir);
        let texto_vinculo = self
            .janela
            .campos
            .get(&ID_VINCULO_TEXTO)
            .cloned()
            .unwrap_or_default();
        self.edit_em(
            ID_VINCULO_TEXTO,
            &texto_vinculo,
            self.x + larg_abrir + self.px(8),
            self.y,
            self.px(210),
        );
        self.y += self.px(34);

        let larg_oferecer = self.largura_rotulo("oferecer o perfil:");
        self.rotulo_em("oferecer o perfil:", self.x, self.y, larg_oferecer);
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
            self.x + larg_oferecer + self.px(8),
            self.y,
            self.px(260),
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Vincular", ID_VINCULAR, EstiloDesenho::Primario),
            (
                "Remover vínculo",
                ID_REMOVER_VINCULO,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
        ]);
        if vinculos.is_empty() {
            self.rotulo_vazio_caixa("Nenhum aplicativo vinculado ainda.");
        } else {
            let linhas: Vec<String> = vinculos
                .iter()
                .map(|(exe, perfil)| format!("{exe}  →  {perfil}"))
                .collect();
            let texto_vinc = linhas.join("\n");
            let pad_x = self.px(10);
            let pad_y = self.px(8);
            let h_texto = medir_altura_texto(
                self.janela.hwnd,
                self.janela.fonte_mono,
                &texto_vinc,
                (self.largura - pad_x * 2).max(self.px(80)),
            );
            let h_caixa = h_texto + pad_y * 2;
            self.paineis.push(PainelVisual {
                rect: RECT {
                    left: self.x,
                    top: self.y,
                    right: self.x + self.largura,
                    bottom: self.y + h_caixa,
                },
                tipo: TipoPainel::Interno,
            });
            self.criar(
                "STATIC",
                &texto_vinc,
                SS_LEFT,
                self.x + pad_x,
                self.y + pad_y,
                (self.largura - pad_x * 2).max(self.px(80)),
                h_texto,
                ID_ROTULO_INTERNO,
                self.janela.fonte_mono,
            );
            self.y += h_caixa + self.px(6);
        }
        self.explicacao("foco_vinculo_processo");
        self.fechar_secao();

        // Cartão 3 — Aplicativos conhecidos rodando
        self.abrir_secao();
        self.subtitulo_secao("Aplicativos que podem rodar");
        self.explicacao("foco_pode_rodar");
        let aplicativos = self.janela.ponte.listar_aplicativos();
        self.janela.assinatura_foco = aplicativos
            .iter()
            .map(|a| a.lower.clone())
            .collect::<Vec<_>>()
            .join("|");
        self.janela.linhas_foco.clear();
        if aplicativos.is_empty() {
            self.rotulo_vazio_caixa("Nenhum aplicativo conhecido rodando agora.");
        }
        for aplicativo in &aplicativos {
            let id = self.prox_linha;
            self.prox_linha += 1;
            self.janela.mapa_ids[self.aba].insert(id, aplicativo.lower.clone());
            let texto = texto_linha_foco(aplicativo);
            let y_linha = self.y;
            let recuo = self.px(26);
            let hwnd = self.caixa_em(
                &texto,
                id,
                aplicativo.marcado || aplicativo.travado,
                self.x + recuo,
                (self.largura - recuo).max(self.px(120)),
                FundoControle::Superficie,
                true,
            );
            // SAFETY: ajudante travado não desmarca sozinho.
            unsafe {
                let _ = EnableWindow(hwnd, !aplicativo.travado);
            }
            self.janela
                .linhas_foco
                .push((aplicativo.lower.clone(), hwnd, id));
            if !aplicativo.filhos.is_empty() {
                let id_seta = self.prox_seta;
                self.prox_seta += 1;
                self.janela.mapa_ids[self.aba].insert(id_seta, aplicativo.lower.clone());
                let aberta = self.janela.filhos_abertos.contains(&aplicativo.lower);
                self.botao_estilizado(
                    "",
                    id_seta,
                    EstiloDesenho::SetinhaLinha {
                        aberta,
                        fundo: FundoControle::Superficie,
                    },
                    self.x,
                    y_linha,
                    self.px(22),
                    self.px(24),
                );
            }
            if self.janela.filhos_abertos.contains(&aplicativo.lower) {
                for filho in &aplicativo.filhos {
                    let x_antigo = self.x;
                    let larg_antiga = self.largura;
                    self.x += self.px(46);
                    self.largura = (self.largura - self.px(46)).max(self.px(120));
                    self.rotulo_apagado(&format!("↳ {filho}"));
                    self.x = x_antigo;
                    self.largura = larg_antiga;
                }
            }
        }
        self.fechar_secao();

        // Cartão 4 — Estado e registro
        self.abrir_secao();
        self.subtitulo_secao("Registro");
        let estado = if foco_ativo {
            format!("Foco ativo com o perfil \"{perfil_em_uso}\".")
        } else {
            "Foco desativado. Use o botão azul abaixo ou Ctrl+Alt+F.".to_string()
        };
        self.rotulo_sec(&estado);
        self.lista_mono(ID_REGISTRO, 150);
        self.fechar_secao();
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

        // Cartão 1 — Perfis de prioridade
        self.abrir_secao();
        self.titulo_secao("Prioridade");
        let larg_rot = self.largura_rotulo("Perfil:");
        self.rotulo_em("Perfil:", self.x, self.y, larg_rot);
        self.combo_em(
            ID_PERFIL_PRIORIDADE,
            &exibidos,
            selecionado,
            self.x + larg_rot + self.px(8),
            self.y,
            self.px(320),
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Salvar perfil", ID_SALVAR_PRIORIDADE, EstiloDesenho::Primario),
            (
                "Novo perfil",
                ID_NOVA_PRIORIDADE,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
            (
                "Excluir perfil",
                ID_EXCLUIR_PRIORIDADE,
                EstiloDesenho::PerigoSuave,
            ),
        ]);
        self.linha_botoes(&[
            (
                "Exportar perfil",
                ID_EXPORTAR,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
            (
                "Importar perfil",
                ID_IMPORTAR,
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                },
            ),
        ]);
        self.explicacao("prioridade_compartilhar");
        self.fechar_secao();

        // Cartão 2 — Aplicativos e níveis
        self.abrir_secao();
        self.subtitulo_secao("Prioridade por aplicativo");
        self.explicacao("prioridade_aplicativos");
        let aplicativos = self.janela.ponte.listar_aplicativos();
        self.janela.assinatura_prioridade = aplicativos
            .iter()
            .map(|a| a.lower.clone())
            .collect::<Vec<_>>()
            .join("|");
        self.janela.linhas_prioridade.clear();
        if aplicativos.is_empty() {
            self.rotulo_vazio_caixa("Nenhum aplicativo conhecido rodando agora.");
        }
        let niveis: Vec<String> = PRIORITY_LEVELS.iter().map(|(n, _)| n.to_string()).collect();
        for aplicativo in &aplicativos {
            let id = self.prox_linha;
            self.prox_linha += 1;
            self.janela.mapa_ids[self.aba].insert(id, aplicativo.lower.clone());
            let larg_combo = self.px(164).min((self.largura * 42) / 100);
            let larg_check = (self.largura - larg_combo - self.px(10)).max(self.px(120));
            let nivel_atual = self
                .janela
                .prioridade_marcados
                .get(&aplicativo.lower)
                .cloned();
            let y_linha = self.y;
            let texto_app = format!("{} — {:.0} MB", aplicativo.nome, aplicativo.memoria_mb);
            let hwnd = self.caixa_em(
                &texto_app,
                id,
                nivel_atual.is_some(),
                self.x,
                larg_check,
                FundoControle::Superficie,
                false,
            );
            let h_check = medir_altura_texto(
                self.janela.hwnd,
                self.janela.fonte_normal,
                &texto_app,
                (larg_check - self.px(22)).max(self.px(60)),
            )
            .max(self.px(28));
            let id_nivel = self.prox_nivel;
            self.prox_nivel += 1;
            self.janela.mapa_ids[self.aba].insert(id_nivel, aplicativo.lower.clone());
            let indice_nivel = nivel_atual
                .as_ref()
                .and_then(|n| niveis.iter().position(|x| x == n))
                .unwrap_or(3); // Normal
            let combo = self.combo_em(
                id_nivel,
                &niveis,
                indice_nivel,
                self.x + self.largura - larg_combo,
                y_linha,
                larg_combo,
            );
            self.janela
                .linhas_prioridade
                .push((aplicativo.lower.clone(), hwnd, combo, id));
            self.y += h_check + self.px(6);
        }
        self.espaco(4);
        self.botao(
            "Aplicar prioridade agora",
            ID_APLICAR_PRIORIDADE,
            EstiloDesenho::Primario,
        );
        self.fechar_secao();

        // Cartão 3 — Perfis ligados
        self.abrir_secao();
        self.subtitulo_secao("Perfis de foco ligados");
        self.explicacao("prioridade_perfis_ligados");
        self.rotulo_sec("Ligar este perfil de prioridade aos perfis de foco:");
        for nome in nomes_foco {
            let id = self.prox_ligacao;
            self.prox_ligacao += 1;
            self.janela.mapa_ids[self.aba].insert(id, nome.clone());
            self.caixa(&nome, id, ligadas.contains(&nome));
        }
        self.fechar_secao();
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

        // Cartão 1 — Ativação
        self.abrir_secao();
        self.titulo_secao("Limitador de CPU");
        self.explicacao("cpu_como_trabalha");
        self.explicacao("cpu_desligado_padrao");
        self.caixa(
            "Ligar o limitador de CPU durante o foco",
            ID_LIMITADOR_LIGADO,
            limitador_ligado,
        );
        self.fechar_secao();

        // Cartão 2 — Teto por aplicativo
        self.abrir_secao();
        self.subtitulo_secao("Limite por aplicativo");
        self.explicacao("cpu_limite_aplicativo");
        self.radio("Meio núcleo", ID_OPCAO_MEIO, opcao == "Meio núcleo");
        self.radio("Um núcleo", ID_OPCAO_UM, opcao == "Um núcleo");
        self.radio("Dois núcleos", ID_OPCAO_DOIS, opcao == "Dois núcleos");
        self.radio(
            "Personalizado (porcentagem do processador)",
            ID_OPCAO_PERSONALIZADO,
            opcao == "Personalizado",
        );
        self.espaco(4);
        let texto_personalizado = self
            .janela
            .campos
            .get(&ID_PERSONALIZADO_TEXTO)
            .cloned()
            .unwrap_or_else(|| formatar_percent(personalizado).trim_end_matches('%').to_string());
        let larg_pct = self.largura_rotulo("Porcentagem:");
        self.rotulo_em("Porcentagem:", self.x, self.y, larg_pct);
        self.edit_em(
            ID_PERSONALIZADO_TEXTO,
            &texto_personalizado,
            self.x + larg_pct + self.px(8),
            self.y,
            self.px(92),
        );
        self.y += self.px(34);

        let resumo_maquina = format!(
            "Nesta máquina ({nucleos_fisicos} núcleos físicos): o limite escolhido é {}.",
            formatar_percent(teto)
        );
        self.explicacao_com_texto("cpu_quanto_nesta_maquina", Some(&resumo_maquina));
        self.rotulo_apagado(&resumo_maquina);

        let texto_comp = texto_compensacao_teto(teto);
        self.explicacao_com_texto("cpu_ajuste_media", Some(&texto_comp));
        self.rotulo_apagado(&texto_comp);

        self.divisor();
        self.explicacao("cpu_esperar");
        let larg_esp = self.largura_rotulo("Esperar antes de limitar (segundos):");
        let texto_espera = self
            .janela
            .campos
            .get(&ID_ESPERA_TEXTO)
            .cloned()
            .unwrap_or_else(|| espera.to_string());
        if larg_esp + self.px(84) <= self.largura {
            self.rotulo_em(
                "Esperar antes de limitar (segundos):",
                self.x,
                self.y,
                larg_esp,
            );
            self.edit_em(
                ID_ESPERA_TEXTO,
                &texto_espera,
                self.x + larg_esp + self.px(8),
                self.y,
                self.px(72),
            );
            self.y += self.px(34);
        } else {
            self.rotulo_sec("Esperar antes de limitar (segundos):");
            self.edit_em(ID_ESPERA_TEXTO, &texto_espera, self.x, self.y, self.px(72));
            self.y += self.px(34);
        }
        self.fechar_secao();

        // Cartão 3 — Núcleos e disco
        self.abrir_secao();
        self.subtitulo_secao("Núcleos e disco do fundo");
        self.explicacao("cpu_afinidade");
        self.caixa(
            "Mandar o fundo para poucos núcleos",
            ID_AFINIDADE,
            afinidade,
        );
        let larg_nuc = self.largura_rotulo("Núcleos só para o fundo:");
        self.rotulo_em("Núcleos só para o fundo:", self.x, self.y, larg_nuc);
        let opcoes: Vec<String> = opcoes_fundo.iter().map(|n| n.to_string()).collect();
        let selecionado = opcoes
            .iter()
            .position(|n| n == &nucleos_fundo.to_string())
            .unwrap_or(0);
        self.combo_em(
            ID_NUCLEOS_FUNDO,
            &opcoes,
            selecionado,
            self.x + larg_nuc + self.px(8),
            self.y,
            self.px(92),
        );
        self.y += self.px(34);
        self.divisor();
        self.explicacao("cpu_prioridade_disco");
        self.caixa(
            "Baixar a prioridade de disco do fundo",
            ID_DISCO,
            disco,
        );
        self.fechar_secao();

        // Cartão 4 — Limitados agora
        self.abrir_secao();
        self.subtitulo_secao("Limitados nesta ativação do foco");
        self.lista_mono(ID_LIMITADOS, 170);
        self.fechar_secao();
    }

    pub(crate) fn pagina_valvula(&mut self) {
        let valvula_ligada = self.janela.ponte.valvula_ligada();
        let valvula_limite = self.janela.ponte.valvula_limite_cpu();

        // Cartão 1 — Chave geral
        self.abrir_secao();
        self.titulo_secao("Válvula de escape");
        self.explicacao("valvula_como_trabalha");
        self.caixa(
            "Válvula de escape ligada (recomendado)",
            ID_VALVULA_LIGADA,
            valvula_ligada,
        );
        if !valvula_ligada {
            self.espaco(4);
            self.rotulo_aviso_caixa(
                "Desligada por você: nenhuma proteção da válvula age. \
                 O resto do Modo Foco continua igual.",
            );
        }
        self.fechar_secao();

        // Cartão 2 — Proteções e limite próprio
        self.abrir_secao();
        self.subtitulo_secao("Como ela protege");
        self.explicacao("valvula_erro_interno");
        self.explicacao("valvula_renascendo");
        self.explicacao("valvula_windows_recusando");
        self.explicacao("valvula_cpu_propria");
        self.espaco(4);
        let larg_lim = self.largura_rotulo("Limite do próprio Modo Foco (%):");
        let texto_limite = self
            .janela
            .campos
            .get(&ID_VALVULA_LIMITE)
            .cloned()
            .unwrap_or_else(|| formatar_percent(valvula_limite).trim_end_matches('%').to_string());
        if larg_lim + self.px(92) <= self.largura {
            self.rotulo_em(
                "Limite do próprio Modo Foco (%):",
                self.x,
                self.y,
                larg_lim,
            );
            self.edit_em(
                ID_VALVULA_LIMITE,
                &texto_limite,
                self.x + larg_lim + self.px(8),
                self.y,
                self.px(80),
            );
            self.y += self.px(34);
        } else {
            self.rotulo_sec("Limite do próprio Modo Foco (%):");
            self.edit_em(ID_VALVULA_LIMITE, &texto_limite, self.x, self.y, self.px(80));
            self.y += self.px(34);
        }
        self.botao("Salvar válvula", ID_VALVULA_SALVAR, EstiloDesenho::Primario);
        self.explicacao("valvula_fechamento_fora");
        self.fechar_secao();

        // Cartão 3 — Registro da válvula
        self.abrir_secao();
        self.subtitulo_secao("Registro da válvula");
        self.explicacao("valvula_registro");
        self.lista_mono(ID_VALVULA_REGISTRO, 190);
        self.fechar_secao();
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

        // Cartão 1 — Durante o foco
        self.abrir_secao();
        self.titulo_secao("Configurações");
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
        self.fechar_secao();

        // Cartão 2 — Atualizações
        self.abrir_secao();
        self.subtitulo_secao("Atualizações");
        self.explicacao("config_atualizacao");
        self.caixa(
            "Perguntar de atualização também com o aplicativo aberto",
            ID_CFG_ATUALIZACAO_ABERTO,
            cfg_atualizacao,
        );
        let larg_int = self.largura_rotulo("Perguntar a cada (minutos):");
        let intervalos: Vec<String> = UPDATE_INTERVALS.iter().map(|n| n.to_string()).collect();
        let selecionado = intervalos
            .iter()
            .position(|n| n == &cfg_intervalo)
            .unwrap_or(3);
        if larg_int + self.px(102) <= self.largura {
            self.rotulo_em("Perguntar a cada (minutos):", self.x, self.y, larg_int);
            self.combo_em(
                ID_CFG_INTERVALO,
                &intervalos,
                selecionado,
                self.x + larg_int + self.px(8),
                self.y,
                self.px(90),
            );
            self.y += self.px(34);
        } else {
            self.rotulo_sec("Perguntar a cada (minutos):");
            self.combo_em(ID_CFG_INTERVALO, &intervalos, selecionado, self.x, self.y, self.px(90));
            self.y += self.px(34);
        }
        self.fechar_secao();

        // Cartão 3 — Memória de quem voltar
        self.abrir_secao();
        self.subtitulo_secao("Memória de quem voltar");
        self.explicacao("config_memoria_voltar");
        let larg_ram = self.largura_rotulo("Fechar quem voltar acima de (MB, 0 desliga):");
        let texto_ram = self
            .janela
            .campos
            .get(&ID_CFG_RAM_VOLTAR)
            .cloned()
            .unwrap_or_else(|| format!("{cfg_ram:.0}"));
        if larg_ram + self.px(92) <= self.largura {
            self.rotulo_em(
                "Fechar quem voltar acima de (MB, 0 desliga):",
                self.x,
                self.y,
                larg_ram,
            );
            self.edit_em(
                ID_CFG_RAM_VOLTAR,
                &texto_ram,
                self.x + larg_ram + self.px(8),
                self.y,
                self.px(80),
            );
            self.y += self.px(34);
        } else {
            self.rotulo_sec("Fechar quem voltar acima de (MB, 0 desliga):");
            self.edit_em(ID_CFG_RAM_VOLTAR, &texto_ram, self.x, self.y, self.px(80));
            self.y += self.px(34);
        }
        self.botao(
            "Salvar memória de quem voltar",
            ID_CFG_RAM_SALVAR,
            EstiloDesenho::Primario,
        );
        self.fechar_secao();

        // Cartão 4 — Ícones ocultos
        self.abrir_secao();
        self.subtitulo_secao("Bandeja do Windows");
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
        self.fechar_secao();

        // Cartão 5 — Ferramentas
        self.abrir_secao();
        self.subtitulo_secao("Ferramentas");
        self.explicacao("config_assistente");
        self.botao(
            "Reabrir o assistente inicial",
            ID_CFG_ASSISTENTE,
            EstiloDesenho::Secundario {
                fundo: FundoControle::Superficie,
            },
        );
        self.explicacao("config_copias_antigas");
        self.botao(
            "Limpar cópias antigas da pasta",
            ID_CFG_COPIAS,
            EstiloDesenho::Secundario {
                fundo: FundoControle::Superficie,
            },
        );
        self.fechar_secao();

        // Cartão 6 — Limpar / desinstalar
        self.abrir_secao();
        self.subtitulo_secao("Limpar ou remover");
        self.explicacao("config_limpar_dados");
        self.botao(
            "Limpar perfis e configurações",
            ID_CFG_LIMPAR,
            EstiloDesenho::PerigoSuave,
        );
        self.explicacao("config_desinstalar");
        self.botao(
            "Desinstalar o Modo Foco",
            ID_CFG_DESINSTALAR,
            EstiloDesenho::PerigoSuave,
        );
        self.divisor();
        self.rotulo_apagado(&format!("Modo Foco v{VERSAO}"));
        self.fechar_secao();
    }

    pub(crate) fn pagina_novidades(&mut self) {
        self.abrir_secao();
        self.titulo_secao("Novidades");
        self.rotulo_apagado(
            "O que mudou nas últimas versões. Clique na setinha da versão \
             para ver os assuntos, e na setinha do assunto para ler.",
        );
        self.espaco(4);
        // Mostra as três versões reais do Python (v1.14, v1.13 e v1.12),
        // mantendo tudo fechado ao abrir, sem alterar `crates/core/src/data.rs`.
        for (versao, assuntos) in NOVIDADES.iter().filter(|(v, _)| *v != "v2.0").take(3) {
            let chave_versao = format!("nov:{versao}");
            let aberta = self.janela.novidades_abertas.contains(&chave_versao);
            let id = self.prox_explicacao;
            self.prox_explicacao += 1;
            self.janela.mapa_ids[self.aba].insert(id, chave_versao);
            let altura = self.px(28);
            let hwnd_v = self.botao_estilizado(
                versao,
                id,
                EstiloDesenho::Explicacao {
                    aberta,
                    fundo: FundoControle::Superficie,
                    negrito: true,
                },
                self.x,
                self.y,
                self.largura,
                altura,
            );
            enviar(
                hwnd_v,
                WM_SETFONT,
                WPARAM(self.janela.fonte_negrito.0 as usize),
                LPARAM(1),
            );
            self.y += altura + self.px(2);
            if aberta {
                for (indice, (titulo, texto)) in assuntos.iter().enumerate() {
                    let chave = format!("nov:{versao}:{indice}");
                    let aberta_assunto = self.janela.novidades_abertas.contains(&chave);
                    let id_assunto = self.prox_explicacao;
                    self.prox_explicacao += 1;
                    self.janela.mapa_ids[self.aba].insert(id_assunto, chave);
                    let recuo = self.px(18);
                    let h_assunto = medir_altura_texto(
                        self.janela.hwnd,
                        self.janela.fonte_medium,
                        titulo,
                        (self.largura - recuo - self.px(24)).max(self.px(100)),
                    )
                    .max(self.px(24))
                        + self.px(4);
                    self.janela.estilos_botoes.insert(
                        id_assunto,
                        EstiloDesenho::Explicacao {
                            aberta: aberta_assunto,
                            fundo: FundoControle::Superficie,
                            negrito: false,
                        },
                    );
                    self.criar(
                        "BUTTON",
                        titulo,
                        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
                        self.x + recuo,
                        self.y,
                        (self.largura - recuo).max(self.px(120)),
                        h_assunto,
                        id_assunto,
                        self.janela.fonte_medium,
                    );
                    self.y += h_assunto + self.px(1);
                    if aberta_assunto {
                        let x_antigo = self.x;
                        let largura_antiga = self.largura;
                        self.x += self.px(38);
                        self.largura = (self.largura - self.px(38)).max(self.px(100));
                        self.rotulo_apagado(texto);
                        self.x = x_antigo;
                        self.largura = largura_antiga;
                        self.espaco(3);
                    }
                }
            }
            self.espaco(2);
        }
        self.fechar_secao();

        self.abrir_secao();
        self.subtitulo_secao("Site oficial");
        self.rotulo_apagado("Versões mais antigas e download direto ficam no site:");
        self.botao(
            "Abrir o site do Modo Foco",
            ID_SITE,
            EstiloDesenho::Primario,
        );
        self.fechar_secao();
    }

    pub(crate) fn pagina_ajuda(&mut self) {
        self.abrir_secao();
        self.titulo_secao("Ajuda");
        let texto_ajuda = AJUDA.replace('\n', "\r\n");
        let altura = medir_altura_texto(
            self.janela.hwnd,
            self.janela.fonte_normal,
            AJUDA,
            (self.largura - self.px(12)).max(self.px(160)),
        ) + self.px(28);
        self.criar(
            "EDIT",
            &texto_ajuda,
            ES_LEFT as u32
                | ES_MULTILINE as u32
                | ES_READONLY as u32
                | ES_WANTRETURN as u32,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_AJUDA,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(4);
        self.fechar_secao();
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
