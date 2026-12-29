//! Comandos dos botões, abas escuras, checkboxes/radios owner-drawn,
//! validação enquanto digita e salvamentos na ponte real.

use super::*;

impl Janela {
    pub(crate) fn mapa_id(&self, id: i32) -> Option<String> {
        self.mapa_ids[self.aba]
            .get(&id)
            .cloned()
            .or_else(|| self.mapa_ids.iter().find_map(|m| m.get(&id).cloned()))
    }

    pub(crate) fn comando(&mut self, id: i32, codigo: u32) {
        // Troca entre as 7 abas escuras owner-drawn.
        if (ID_ABA_BASE..ID_ABA_BASE + 7).contains(&id) {
            self.mostrar_aba((id - ID_ABA_BASE) as usize);
            return;
        }
        // Explicações e novidades (setinhas).
        if (ID_EXPLICACAO_BASE..ID_LINHA_BASE).contains(&id) {
            if let Some(chave) = self.mapa_id(id) {
                if chave.starts_with("nov:") {
                    if !self.novidades_abertas.remove(&chave) {
                        self.novidades_abertas.insert(chave);
                    }
                    self.reconstruir_pagina(5);
                } else {
                    if !self.explicacoes_abertas.remove(&chave) {
                        self.explicacoes_abertas.insert(chave);
                    }
                    self.reconstruir_pagina(self.aba);
                }
            }
            return;
        }
        // Setinha de ajudantes na lista da aba Foco.
        if (ID_SETINHA_BASE..ID_NIVEL_BASE).contains(&id) {
            if let Some(lower) = self.mapa_id(id) {
                if !self.filhos_abertos.remove(&lower) {
                    self.filhos_abertos.insert(lower);
                }
                self.reconstruir_pagina(0);
            }
            return;
        }
        // Linhas de aplicativo (Foco marca família, Prioridade marca nível).
        if (ID_LINHA_BASE..ID_SETINHA_BASE).contains(&id) {
            if let Some(lower) = self.mapa_id(id) {
                if self.aba == 0 {
                    // Ajudante travado não desmarca sozinho.
                    let bloqueado = self
                        .ponte
                        .listar_aplicativos()
                        .iter()
                        .find(|a| a.lower == lower)
                        .map(|a| a.travado)
                        .unwrap_or(false);
                    if bloqueado {
                        return;
                    }
                    let marcado_agora = self.alternar_ui(id);
                    self.ponte.alternar_marcacao(&lower, marcado_agora);
                    self.refresh_listas(true);
                } else if self.aba == 1 {
                    let marcado_agora = self.alternar_ui(id);
                    let nivel = self
                        .linhas_prioridade
                        .iter()
                        .find(|(l, _, _, _)| *l == lower)
                        .map(|(_, _, combo, _)| {
                            let indice = selecao_combo(*combo).max(0) as usize;
                            PRIORITY_LEVELS
                                .get(indice)
                                .map(|(n, _)| n.to_string())
                                .unwrap_or_else(|| "Normal".to_string())
                        })
                        .unwrap_or_else(|| "Normal".to_string());
                    if marcado_agora {
                        self.prioridade_marcados.insert(lower, nivel);
                    } else {
                        self.prioridade_marcados.remove(&lower);
                    }
                }
            }
            return;
        }
        // Nível de prioridade mudou na linha.
        if (ID_NIVEL_BASE..ID_LIGACAO_BASE).contains(&id) && codigo == CBN_SELCHANGE {
            if let Some(lower) = self.mapa_id(id) {
                if self.prioridade_marcados.contains_key(&lower) {
                    let nivel = self
                        .linhas_prioridade
                        .iter()
                        .find(|(l, _, _, _)| *l == lower)
                        .map(|(_, _, combo, _)| {
                            let indice = selecao_combo(*combo).max(0) as usize;
                            PRIORITY_LEVELS
                                .get(indice)
                                .map(|(n, _)| n.to_string())
                                .unwrap_or_else(|| "Normal".to_string())
                        })
                        .unwrap_or_else(|| "Normal".to_string());
                    self.prioridade_marcados.insert(lower, nivel);
                }
            }
            return;
        }
        // Ligação prioridade <-> perfil de foco.
        if id >= ID_LIGACAO_BASE {
            if let Some(perfil) = self.mapa_id(id) {
                let ligado = self.alternar_ui(id);
                self.ponte.alternar_ligacao_prioridade(&perfil, ligado);
            }
            return;
        }
        match id {
            ID_TOGGLE => self.alternar_foco(true),
            ID_PERFIL_FOCO if codigo == CBN_SELCHANGE => {
                if let Some(nome) = self.nome_selecionado_combo(ID_PERFIL_FOCO, true) {
                    self.ponte.selecionar_perfil(&nome);
                    self.reconstruir_pagina(0);
                    self.atualizar_cabecalho();
                }
            }
            ID_SALVAR_PERFIL => {
                self.ponte.salvar_perfil_atual();
                self.refresh_listas(true);
            }
            ID_NOVO_PERFIL => {
                if let Some(nome) = dialogo_texto(self.hwnd, "Novo perfil", "Nome do perfil:") {
                    match self.ponte.novo_perfil(&nome) {
                        Ok(()) => {
                            self.reconstruir_pagina(0);
                            self.reconstruir_pagina(1);
                        }
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_EXCLUIR_PERFIL => {
                let nome = self.ponte.perfil_atual.clone();
                if perguntar_sim_nao(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir o perfil \"{nome}\"?"),
                ) {
                    match self.ponte.excluir_perfil_atual() {
                        Ok(()) => {
                            self.reconstruir_pagina(0);
                            self.reconstruir_pagina(1);
                        }
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_EXPORTAR => self.exportar(),
            ID_IMPORTAR => self.importar(),
            ID_VINCULAR => {
                let texto = self
                    .controle(ID_VINCULO_TEXTO)
                    .map(texto_controle)
                    .unwrap_or_default();
                let perfil = self
                    .nome_selecionado_combo(ID_VINCULO_PERFIL, true)
                    .unwrap_or_else(|| self.ponte.perfil_atual.clone());
                match self.ponte.vincular(&texto, &perfil) {
                    Ok(_) => {
                        self.campos.remove(&ID_VINCULO_TEXTO);
                        self.reconstruir_pagina(0);
                    }
                    Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                }
            }
            ID_REMOVER_VINCULO => {
                let texto = self
                    .controle(ID_VINCULO_TEXTO)
                    .map(texto_controle)
                    .unwrap_or_default();
                let base = texto
                    .trim()
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_lowercase();
                if base.is_empty() {
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        "Escreva o nome do aplicativo vinculado para remover.",
                    );
                    return;
                }
                let exe = if base.ends_with(".exe") {
                    base
                } else {
                    format!("{base}.exe")
                };
                self.ponte.remover_vinculo(&exe);
                self.campos.remove(&ID_VINCULO_TEXTO);
                self.reconstruir_pagina(0);
            }
            ID_PERFIL_PRIORIDADE if codigo == CBN_SELCHANGE => {
                if let Some(nome) = self.nome_selecionado_combo(ID_PERFIL_PRIORIDADE, false) {
                    self.ponte.selecionar_prioridade(&nome);
                    self.prioridade_marcados = self.ponte.niveis_prioridade();
                    self.reconstruir_pagina(1);
                }
            }
            ID_SALVAR_PRIORIDADE => {
                let visiveis: BTreeSet<String> = self
                    .linhas_prioridade
                    .iter()
                    .map(|(lower, _, _, _)| lower.clone())
                    .collect();
                let marcados = self.prioridade_marcados.clone();
                self.ponte.salvar_prioridade(&marcados, &visiveis);
                self.refresh_listas(true);
            }
            ID_NOVA_PRIORIDADE => {
                if let Some(nome) =
                    dialogo_texto(self.hwnd, "Novo perfil de prioridade", "Nome do perfil:")
                {
                    match self.ponte.novo_perfil_prioridade(&nome) {
                        Ok(()) => {
                            self.prioridade_marcados = self.ponte.niveis_prioridade();
                            self.reconstruir_pagina(1);
                        }
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_EXCLUIR_PRIORIDADE => {
                let nome = self.ponte.prioridade_selecionada();
                if perguntar_sim_nao(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir o perfil de prioridade \"{nome}\"?"),
                ) {
                    match self.ponte.excluir_prioridade_selecionada() {
                        Ok(()) => {
                            self.prioridade_marcados = self.ponte.niveis_prioridade();
                            self.reconstruir_pagina(1);
                        }
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_APLICAR_PRIORIDADE => {
                if self
                    .prioridade_marcados
                    .values()
                    .any(|nivel| nivel == "Tempo real")
                    && !perguntar_sim_nao(
                        self.hwnd,
                        "Prioridade",
                        "Tempo real pode travar o PC. Aplicar mesmo assim?",
                    )
                {
                    return;
                }
                let marcados = self.prioridade_marcados.clone();
                self.ponte.aplicar_prioridade_agora(&marcados);
                self.refresh_listas(true);
            }
            ID_LIMITADOR_LIGADO => {
                self.alternar_ui(ID_LIMITADOR_LIGADO);
                self.salvar_limitador();
                self.reconstruir_pagina(2);
            }
            ID_OPCAO_MEIO | ID_OPCAO_UM | ID_OPCAO_DOIS | ID_OPCAO_PERSONALIZADO => {
                for opcao_id in [
                    ID_OPCAO_MEIO,
                    ID_OPCAO_UM,
                    ID_OPCAO_DOIS,
                    ID_OPCAO_PERSONALIZADO,
                ] {
                    self.definir_marcado_ui(opcao_id, opcao_id == id);
                }
                self.salvar_limitador();
                self.reconstruir_pagina(2);
            }
            ID_PERSONALIZADO_TEXTO | ID_ESPERA_TEXTO if codigo == EN_CHANGE => {
                self.validar_campo(id);
            }
            ID_AFINIDADE | ID_DISCO => {
                self.alternar_ui(id);
                self.salvar_fundo();
            }
            ID_NUCLEOS_FUNDO if codigo == CBN_SELCHANGE => {
                self.salvar_fundo();
            }
            ID_VALVULA_LIGADA => {
                let ligada = self.alternar_ui(ID_VALVULA_LIGADA);
                let limite = self.ponte.valvula_limite_cpu();
                self.ponte.definir_valvula(ligada, limite);
                self.reconstruir_pagina(3);
            }
            ID_VALVULA_LIMITE if codigo == EN_CHANGE => {
                self.validar_campo(id);
            }
            ID_VALVULA_SALVAR => {
                let ligada = self.marcado_ui(ID_VALVULA_LIGADA);
                let texto = self
                    .controle(ID_VALVULA_LIMITE)
                    .map(texto_controle)
                    .unwrap_or_default();
                let limite =
                    parse_percent(&texto, self.ponte.valvula_limite_cpu()).clamp(1.0, 50.0);
                self.ponte.definir_valvula(ligada, limite);
                self.campos.remove(&ID_VALVULA_LIMITE);
                self.reconstruir_pagina(3);
            }
            ID_CFG_REABRIR => {
                let valor = self.alternar_ui(id);
                self.ponte.definir_config_bool("reabrir_fechadas", valor);
            }
            ID_CFG_FECHAR_VINCULADO => {
                let valor = self.alternar_ui(id);
                self.ponte
                    .definir_config_bool("restaurar_ao_fechar_jogo", valor);
            }
            ID_CFG_JOGO_ABRIR => {
                let valor = self.alternar_ui(id);
                self.ponte
                    .definir_config_bool("ativar_ao_abrir_jogo", valor);
            }
            ID_CFG_ATUALIZACAO_ABERTO => {
                let valor = self.alternar_ui(id);
                self.ponte
                    .definir_config_bool("perguntar_atualizacao_aberto", valor);
            }
            ID_CFG_INTERVALO if codigo == CBN_SELCHANGE => {
                if let Some(hwnd) = self.controle(ID_CFG_INTERVALO) {
                    let indice = selecao_combo(hwnd).max(0) as usize;
                    if let Some(minutos) = UPDATE_INTERVALS.get(indice) {
                        self.ponte.definir_intervalo_atualizacao(*minutos);
                    }
                }
            }
            ID_CFG_RAM_VOLTAR if codigo == EN_CHANGE => {
                self.validar_campo(id);
            }
            ID_CFG_RAM_SALVAR => {
                let texto = self
                    .controle(ID_CFG_RAM_VOLTAR)
                    .map(texto_controle)
                    .unwrap_or_default();
                let valor: f64 = texto.trim().replace(',', ".").parse().unwrap_or(0.0);
                self.ponte.definir_ram_voltar(valor.max(0.0));
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    if valor > 0.0 {
                        "Quem voltar acima desse tamanho fecha de novo durante o foco."
                    } else {
                        "Desligado: ninguém fecha de novo."
                    },
                );
            }
            ID_CFG_MINIMIZAR_OCULTOS => {
                let valor = self.alternar_ui(id);
                self.ponte.definir_config_bool("minimizar_ocultos", valor);
            }
            ID_CFG_FECHAR_OCULTOS => {
                let valor = self.alternar_ui(id);
                self.ponte.definir_config_bool("fechar_ocultos", valor);
            }
            ID_CFG_ASSISTENTE => {
                let itens = self.ponte.rever_assistente();
                self.abrir_cartao(Cartao::Assistente { itens, indice: 0 });
            }
            ID_CFG_COPIAS => {
                let copias = self.ponte.copias_antigas_pendentes();
                if copias.is_empty() {
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        "Não há cópias antigas para limpar na pasta do aplicativo.",
                    );
                } else {
                    let lista = copias
                        .iter()
                        .map(|n| format!("- {n}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if perguntar_sim_nao(
                        self.hwnd,
                        "Cópias antigas",
                        &format!(
                            "Mandar estas cópias antigas da pasta do aplicativo para a Lixeira?\n\n{lista}"
                        ),
                    ) {
                        if self.ponte.excluir_copias_antigas() {
                            mensagem(self.hwnd, "Modo Foco", "Cópias antigas limpas.");
                        }
                    }
                }
            }
            ID_CFG_LIMPAR => {
                if self.ponte.foco_ativo {
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        "O foco está ativo, então não vou limpar nada agora. Desative o foco e tente de novo.",
                    );
                    return;
                }
                if perguntar_sim_nao(
                    self.hwnd,
                    "Limpar perfis e configurações",
                    "Mandar perfis e configurações para a Lixeira e fechar \
                     para abrir limpo? O aplicativo continua instalado.",
                ) {
                    match self.ponte.limpar_dados() {
                        Ok(()) => self.fechar_janela(),
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_CFG_DESINSTALAR => {
                if self.ponte.foco_ativo {
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        "O foco está ativo, então não vou desinstalar nada agora. Desative o foco e tente de novo.",
                    );
                    return;
                }
                if perguntar_sim_nao(
                    self.hwnd,
                    "Desinstalar o Modo Foco",
                    "Remover o Modo Foco de verdade, com perfis, configurações \
                     e atalhos? Tudo vai para a Lixeira.",
                ) {
                    match self.ponte.desinstalar() {
                        Ok(()) => self.fechar_janela(),
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_SITE => {
                modo_foco_win::abrir_caminho(SITE, None);
            }
            ID_CARTAO_1 => self.cartao_botao(1),
            ID_CARTAO_2 => self.cartao_botao(2),
            ID_CARTAO_3 => self.cartao_botao(3),
            _ => {}
        }
    }

    pub(crate) fn nome_selecionado_combo(&self, id: i32, foco: bool) -> Option<String> {
        let hwnd = self.controle(id)?;
        let indice = selecao_combo(hwnd);
        if indice < 0 {
            return None;
        }
        let nomes = if foco {
            self.ponte.nomes_perfis()
        } else {
            self.ponte.nomes_prioridade()
        };
        let limite = if id == ID_VINCULO_PERFIL {
            NOME_PERFIL_LIMITE_VINCULO
        } else if foco {
            NOME_PERFIL_LIMITE_FOCO
        } else {
            NOME_PERFIL_LIMITE_PRIORIDADE
        };
        let exibicao = mapa_exibicao(&nomes, limite);
        exibicao.values().nth(indice as usize).cloned()
    }

    /// Validação enquanto digita: caractere inválido volta ao último válido.
    pub(crate) fn validar_campo(&mut self, id: i32) {
        let Some(hwnd) = self.controle(id) else {
            return;
        };
        let texto = texto_controle(hwnd);
        let tipo = match id {
            ID_PERSONALIZADO_TEXTO => TipoCaixa::Percentual {
                min: 0.1,
                max: 100.0,
            },
            ID_VALVULA_LIMITE => TipoCaixa::Percentual {
                min: 1.0,
                max: 50.0,
            },
            ID_ESPERA_TEXTO => TipoCaixa::Segundos { min: 0, max: 30 },
            ID_CFG_RAM_VOLTAR => TipoCaixa::Megabytes { min: 0 },
            _ => TipoCaixa::NomeAplicativo,
        };
        if aceita_digitando(tipo, &texto) {
            self.ultimos_validos.insert(id, texto.clone());
            self.campos.insert(id, texto);
            if id == ID_PERSONALIZADO_TEXTO || id == ID_ESPERA_TEXTO {
                self.salvar_limitador();
            }
        } else if let Some(valido) = self.ultimos_validos.get(&id).cloned() {
            definir_texto(hwnd, &valido);
        }
    }

    pub(crate) fn salvar_limitador(&mut self) {
        let ligado = self.marcado_ui(ID_LIMITADOR_LIGADO);
        let opcao = if self.marcado_ui(ID_OPCAO_MEIO) {
            "Meio núcleo"
        } else if self.marcado_ui(ID_OPCAO_DOIS) {
            "Dois núcleos"
        } else if self.marcado_ui(ID_OPCAO_PERSONALIZADO) {
            "Personalizado"
        } else {
            "Um núcleo"
        };
        let (_, _, personalizado_atual) = self.ponte.teto_limitador();
        let texto_personalizado = self
            .controle(ID_PERSONALIZADO_TEXTO)
            .map(texto_controle)
            .unwrap_or_default();
        let personalizado = parse_percent(&texto_personalizado, personalizado_atual);
        let texto_espera = self
            .controle(ID_ESPERA_TEXTO)
            .map(texto_controle)
            .unwrap_or_default();
        let espera: i64 = texto_espera
            .trim()
            .parse()
            .unwrap_or_else(|_| self.ponte.espera_limitador());
        self.ponte
            .definir_limitador(ligado, opcao, personalizado, espera);
    }

    pub(crate) fn salvar_fundo(&mut self) {
        let afinidade = self.marcado_ui(ID_AFINIDADE);
        let disco = self.marcado_ui(ID_DISCO);
        let nucleos = self
            .controle(ID_NUCLEOS_FUNDO)
            .map(|hwnd| {
                let indice = selecao_combo(hwnd).max(0) as usize;
                self.ponte
                    .opcoes_nucleos_fundo()
                    .get(indice)
                    .copied()
                    .unwrap_or(2)
            })
            .unwrap_or(2);
        self.ponte.definir_fundo(afinidade, nucleos, disco);
    }
}
