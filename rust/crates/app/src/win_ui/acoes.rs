//! Ações da interface (cada clique/tecla) e o controlador do timer:
//! bandeja, atalho, segunda instância, atualização, assistente, atalho de
//! mesa, cópias antigas, ofertas de vínculo, listas e registro. Nenhuma
//! regra aqui: tudo chama a ponte, com as mesmas confirmações do Python.

use super::dialogos::{abrir, aviso, confirmar_destrutivo, AcaoBotao, BotaoDlg, Linha, Spec};
use super::dialogos::{dialogo_abrir_arquivo, dialogo_pasta, dialogo_salvar_arquivo, mensagem, mensagem_erro, pedir_nome, perguntar_sim_nao};
use super::*;
use modo_foco_core::data::{CLOSEABLE, PROTECTED};
use modo_foco_core::export_import::nome_arquivo_perfil;

impl Janela {
    pub(crate) fn ativar(&mut self, id: &Id) {
        match id {
            Id::Aba(i) => {
                self.aba = *i;
                self.ui.combo_aberto = None;
                super::combo::fechar();
            }
            Id::Explicacao(chave) => {
                if !self.ui.explicacoes_abertas.remove(chave) {
                    self.ui.explicacoes_abertas.insert(*chave);
                }
            }
            Id::FocoSeta(lower) => {
                if !self.ui.filhos_abertos.remove(lower) {
                    self.ui.filhos_abertos.insert(lower.clone());
                }
            }
            Id::FocoCaixa(lower) => {
                let travado = self.foto.as_ref().and_then(|f| f.linhas.iter().find(|l| l.lower == *lower)).map(|l| l.travado).unwrap_or(false);
                if !travado {
                    let marcado = self.ponte.marcados.contains(lower);
                    self.ponte.alternar_marcacao(lower, !marcado);
                    self.atualizar_listas();
                }
            }
            Id::PerfilFoco => {
                let nomes = self.ponte.nomes_perfis();
                let mapa = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_FOCO);
                self.abrir_combo(Id::PerfilFoco, mapa.keys().cloned().collect(), |j, escolhido| {
                    let nomes = j.ponte.nomes_perfis();
                    let mapa = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_FOCO);
                    if let Some(completo) = mapa.get(&escolhido) {
                        let completo = completo.clone();
                        j.ponte.selecionar_perfil(&completo);
                        j.ui.vinculo_perfil = completo;
                        j.atualizar_listas();
                    }
                });
                return;
            }
            Id::SalvarPerfil => {
                self.ponte.salvar_perfil_atual();
            }
            Id::NovoPerfil => {
                if let Some(nome) = pedir_nome(self.hwnd, "Novo perfil", "Nome do perfil:", false) {
                    if let Err(erro) = self.ponte.novo_perfil(&nome) {
                        mensagem(self.hwnd, "Modo Foco", &erro);
                    }
                    self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                    self.atualizar_listas();
                }
                self.despertar();
                return;
            }
            Id::ExcluirPerfil => {
                if self.ponte.nomes_perfis().len() <= 1 {
                    mensagem(self.hwnd, "Modo Foco", "Esse e o unico perfil. Crie outro antes de excluir.");
                } else if perguntar_sim_nao(
                    self.hwnd,
                    "Modo Foco",
                    &format!("Excluir o perfil '{}' de vez?", nome_exibicao(&self.ponte.perfil_atual, NOME_PERFIL_LIMITE_MENSAGEM)),
                ) {
                    if let Err(erro) = self.ponte.excluir_perfil_atual() {
                        mensagem(self.hwnd, "Modo Foco", &erro);
                    }
                    self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                    self.atualizar_listas();
                }
                self.despertar();
                return;
            }
            Id::ExportarFoco => {
                self.exportar_perfis("foco");
                return;
            }
            Id::ExportarPrioridade => {
                self.exportar_perfis("prioridade");
                return;
            }
            Id::ImportarFoco | Id::ImportarPrioridade => {
                self.importar_perfis();
                return;
            }
            Id::SugestaoVinculo(nome) => {
                let nome = nome.clone();
                self.definir_texto_campo(CampoId::VinculoNome, &nome);
                self.despertar();
            }
            Id::Vincular => {
                let nome = nome_vinculo_digitado(&super::campo::ler_texto(self.edits[&CampoId::VinculoNome]));
                let nomes = self.ponte.nomes_perfis();
                let mapa = mapa_exibicao(&nomes, 24);
                let perfil = mapa.get(&self.ui.vinculo_perfil.clone()).cloned();
                if nome.len() <= 4 || perfil.is_none() {
                    mensagem(self.hwnd, "Modo Foco", "Escreva o nome do aplicativo (ex.: bf4.exe) e escolha o perfil para vincular.");
                } else if let Err(erro) = self.ponte.vincular(&nome, &perfil.unwrap_or_default()) {
                    mensagem(self.hwnd, "Modo Foco", &erro);
                }
            }
            Id::RemoverVinculo => {
                let nome = nome_vinculo_digitado(&super::campo::ler_texto(self.edits[&CampoId::VinculoNome]));
                if !self.ponte.vinculos.contains_key(&nome) {
                    mensagem(self.hwnd, "Modo Foco", "Escreva o nome de um aplicativo vinculado para remover o vínculo dele.");
                } else {
                    self.ponte.remover_vinculo(&nome);
                }
            }
            Id::VinculoPerfil => {
                let nomes = self.ponte.nomes_perfis();
                let mapa = mapa_exibicao(&nomes, 24);
                self.abrir_combo(Id::VinculoPerfil, mapa.keys().cloned().collect(), |j, escolhido| {
                    let nomes = j.ponte.nomes_perfis();
                    let mapa = mapa_exibicao(&nomes, 24);
                    if let Some(completo) = mapa.get(&escolhido) {
                        j.ui.vinculo_perfil = completo.clone();
                    }
                });
                return;
            }
            Id::ToggleFoco => self.alternar_foco(),
            Id::PrioridadePerfil => {
                let nomes = self.ponte.nomes_prioridade();
                let mapa = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_PRIORIDADE);
                self.abrir_combo(Id::PrioridadePerfil, mapa.keys().cloned().collect(), |j, escolhido| {
                    let nomes = j.ponte.nomes_prioridade();
                    let mapa = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_PRIORIDADE);
                    if let Some(completo) = mapa.get(&escolhido) {
                        let completo = completo.clone();
                        j.ponte.selecionar_prioridade(&completo);
                        j.reiniciar_marcao_prioridade();
                    }
                });
                return;
            }
            Id::SalvarPrioridade => {
                let marcados: BTreeMap<String, String> = self
                    .ui
                    .prioridade_marcados
                    .iter()
                    .filter(|(_, m)| **m)
                    .filter_map(|(l, _)| self.ui.prioridade_niveis.get(l).map(|n| (l.clone(), n.clone())))
                    .collect();
                let visiveis: BTreeSet<String> = self.prioridade.iter().map(|l| l.lower.clone()).collect();
                self.ponte.salvar_prioridade(&marcados, &visiveis);
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    &format!(
                        "Perfil de Prioridade salvo com {} aplicativo(s).\nEle e reaplicado sozinho a cada 30 segundos \
                         somente durante o foco. Sem foco, nada e reaplicado.\nPara mudar, ajuste as marcacoes e salve de novo.",
                        marcados.len()
                    ),
                );
                self.despertar();
                return;
            }
            Id::NovaPrioridade => {
                if let Some(nome) = pedir_nome(self.hwnd, "Novo perfil de prioridade", "Nome do perfil:", true) {
                    if let Err(erro) = self.ponte.novo_perfil_prioridade(&nome) {
                        mensagem(self.hwnd, "Modo Foco", &erro);
                    }
                    self.reiniciar_marcao_prioridade();
                }
                self.despertar();
                return;
            }
            Id::ExcluirPrioridade => {
                if self.ponte.nomes_prioridade().len() <= 1 {
                    mensagem(self.hwnd, "Modo Foco", "Precisa sobrar pelo menos um perfil.");
                } else if perguntar_sim_nao(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir '{}'?", nome_exibicao(&self.ponte.prioridade_selecionada(), NOME_PERFIL_LIMITE_MENSAGEM)),
                ) {
                    if let Err(erro) = self.ponte.excluir_prioridade_selecionada() {
                        mensagem(self.hwnd, "Modo Foco", &erro);
                    }
                    self.reiniciar_marcao_prioridade();
                }
                self.despertar();
                return;
            }
            Id::AplicarPrioridade => {
                let escolhidos: BTreeMap<String, String> = self
                    .ui
                    .prioridade_marcados
                    .iter()
                    .filter(|(_, m)| **m)
                    .filter_map(|(l, _)| self.ui.prioridade_niveis.get(l).map(|n| (l.clone(), n.clone())))
                    .collect();
                if escolhidos.is_empty() {
                    mensagem(self.hwnd, "Modo Foco", "Marque pelo menos um aplicativo.");
                } else {
                    if escolhidos.values().any(|n| n == "Tempo real")
                        && !perguntar_sim_nao(self.hwnd, "Modo Foco", "Tempo real pode travar o PC inteiro. Aplicar mesmo assim?")
                    {
                        self.despertar();
                        return;
                    }
                    let (aplicados, recusados) = self.ponte.aplicar_prioridade_agora(&escolhidos);
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        &format!("Prioridade aplicada em {aplicados} parte(s) de aplicativo(s).{}", if recusados > 0 {
                            format!("\n{recusados} recusado(s) pelo Windows.")
                        } else {
                            String::new()
                        }),
                    );
                }
                self.despertar();
                return;
            }
            Id::PrioCaixa(lower) => {
                let atual = self.ui.prioridade_marcados.get(lower).copied().unwrap_or(false);
                self.ui.prioridade_marcados.insert(lower.clone(), !atual);
            }
            Id::PrioNivel(lower) => {
                let lower = lower.clone();
                let niveis: Vec<String> = PRIORITY_LEVELS.iter().map(|(n, _)| n.to_string()).collect();
                self.abrir_combo(Id::PrioNivel(lower.clone()), niveis, move |j, escolhido| {
                    j.ui.prioridade_niveis.insert(lower, escolhido);
                });
                return;
            }
            Id::Ligacao(perfil) => {
                let ligado = self.ponte.ligacoes_prioridade().iter().any(|p| p == perfil);
                self.ponte.alternar_ligacao_prioridade(perfil, !ligado);
            }
            Id::LimitadorLigado => {
                let (opcao, _, personalizado) = self.ponte.teto_limitador();
                let ligado = self.ponte.limitador_ligado();
                self.ponte.definir_limitador(!ligado, &opcao, personalizado, self.ponte.espera_limitador());
            }
            Id::LimitadorOpcao => {
                let opcoes: Vec<String> = OPCOES_LIMITADOR.iter().map(|o| o.to_string()).collect();
                self.abrir_combo(Id::LimitadorOpcao, opcoes, |j, escolhido| {
                    let (_, _, personalizado) = j.ponte.teto_limitador();
                    let ligado = j.ponte.limitador_ligado();
                    j.ponte.definir_limitador(ligado, &escolhido, personalizado, j.ponte.espera_limitador());
                });
                return;
            }
            Id::CpuEsperaMais | Id::CpuEsperaMenos => {
                let atual: i64 = self.texto_campo(CampoId::CpuEspera).trim().parse().unwrap_or(3);
                let novo = (atual + if *id == Id::CpuEsperaMais { 1 } else { -1 }).clamp(0, 30);
                self.definir_texto_campo(CampoId::CpuEspera, &novo.to_string());
                self.ao_sair_campo(CampoId::CpuEspera);
            }
            Id::AfinidadeLigado => {
                let afinidade = self.ponte.afinidade_ligada();
                self.ponte.definir_fundo(!afinidade, self.ponte.nucleos_fundo(), self.ponte.disco_ligado());
            }
            Id::NucleosFundo => {
                let opcoes: Vec<String> = self.ponte.opcoes_nucleos_fundo().iter().map(|n| n.to_string()).collect();
                self.abrir_combo(Id::NucleosFundo, opcoes, |j, escolhido| {
                    let nucleos: i64 = escolhido.parse().unwrap_or(2);
                    j.ponte.definir_fundo(j.ponte.afinidade_ligada(), nucleos, j.ponte.disco_ligado());
                });
                return;
            }
            Id::DiscoLigado => {
                let disco = self.ponte.disco_ligado();
                self.ponte.definir_fundo(self.ponte.afinidade_ligada(), self.ponte.nucleos_fundo(), !disco);
            }
            Id::ValvulaLigado => {
                let ligada = self.ponte.valvula_ligada();
                self.ponte.definir_valvula(!ligada, self.ponte.valvula_limite_cpu());
            }
            Id::CfgReabrir => self.alternar_config_bool("reabrir_fechadas", true),
            Id::CfgFecharVinculado => self.alternar_config_bool("restaurar_ao_fechar_jogo", false),
            Id::CfgAtualizacaoAberto => self.alternar_config_bool("perguntar_atualizacao_aberto", true),
            Id::CfgJogoAbrir => self.alternar_config_bool("ativar_ao_abrir_jogo", false),
            Id::CfgFecharOcultos => self.alternar_config_bool("fechar_ocultos", true),
            Id::CfgMinimizarOcultos => self.alternar_config_bool("minimizar_ocultos", false),
            Id::IntervaloOpcao => {
                let mut opcoes: Vec<String> = UPDATE_INTERVALS.iter().map(|m| m.to_string()).collect();
                opcoes.push("Personalizado".to_string());
                self.abrir_combo(Id::IntervaloOpcao, opcoes, |j, escolhido| {
                    if escolhido == "Personalizado" {
                        j.ui.intervalo_personalizado = true;
                        j.definir_texto_campo(CampoId::IntervaloCustom, &update_interval_minutes(&j.ponte.config).to_string());
                    } else {
                        j.ui.intervalo_personalizado = false;
                        if let Ok(minutos) = escolhido.parse::<u64>() {
                            j.ponte.definir_intervalo_atualizacao(minutos);
                        }
                    }
                });
                return;
            }
            Id::RamOpcao => {
                let opcoes: Vec<String> = super::paginas::opcoes_ram();
                self.abrir_combo(Id::RamOpcao, opcoes, |j, escolhido| {
                    match escolhido.as_str() {
                        "Personalizado" => {
                            j.ui.ram_personalizado = true;
                        }
                        "Desligado" => {
                            j.ui.ram_personalizado = false;
                            j.ponte.definir_ram_voltar(0.0);
                        }
                        "250 MB" => j.definir_ram(250.0),
                        "500 MB" => j.definir_ram(500.0),
                        "1 GB" => j.definir_ram(1024.0),
                        "2 GB" => j.definir_ram(2048.0),
                        _ => {}
                    }
                });
                return;
            }
            Id::CfgAssistente => {
                self.cartao = Some(Cartao::Assistente {
                    itens: self.ponte.rever_assistente(),
                    indice: 0,
                });
                self.assistente_concluido = false;
                self.ui.foco = Some(Id::CartaoContinuar);
                if let Some(Cartao::Assistente { itens, .. }) = &self.cartao {
                    if let Some(aba) = itens.first().map(|e| e.aba).and_then(|a| ABAS.iter().position(|n| *n == a)) {
                        self.aba = aba;
                    }
                }
            }
            Id::CfgCopias => {
                self.oferecer_limpeza_copias_antigas(true);
                return;
            }
            Id::CfgLimpar => {
                self.limpar_dados();
                return;
            }
            Id::CfgDesinstalar => {
                self.desinstalar();
                return;
            }
            Id::Site => {
                modo_foco_win::abrir_caminho(SITE, None);
            }
            Id::CartaoContinuar => self.assistente_avancar(),
            Id::CartaoPularEtapa => self.assistente_pular_aba(),
            Id::CartaoPularTudo => self.encerrar_assistente(),
            Id::CartaoSim => {
                self.responder_atalho("sim");
                return;
            }
            Id::CartaoNao => self.responder_atalho("nao"),
            Id::CartaoNunca => self.responder_atalho("nunca"),
            _ => {}
        }
        self.layout_sujo = true;
        self.despertar();
    }

    fn alternar_config_bool(&mut self, chave: &str, padrao: bool) {
        let atual = self.ponte.config_bool(chave, padrao);
        self.ponte.definir_config_bool(chave, !atual);
    }

    fn definir_ram(&mut self, mb: f64) {
        self.ui.ram_personalizado = false;
        self.ponte.definir_ram_voltar(mb);
    }

    /// Marcações da lista de prioridade voltam ao perfil selecionado
    /// (como `_prio_profile_selected` do Python).
    pub(crate) fn reiniciar_marcao_prioridade(&mut self) {
        let niveis = self.ponte.niveis_prioridade();
        self.ui.prioridade_marcados.clear();
        self.ui.prioridade_niveis.clear();
        for linha in &self.prioridade {
            let marcado = niveis.contains_key(&linha.lower);
            self.ui.prioridade_marcados.insert(linha.lower.clone(), marcado);
            self.ui.prioridade_niveis.insert(linha.lower.clone(), niveis.get(&linha.lower).cloned().unwrap_or_else(|| "Alta".to_string()));
        }
    }

    /// Abre o popup de escolha para um item; a escolha volta no fechamento.
    fn abrir_combo(&mut self, id: Id, opcoes: Vec<String>, ao_escolher: impl FnOnce(&mut Janela, String) + 'static) {
        let Some((_, rect)) = self.item_em_tela(&id) else {
            return;
        };
        let selecionado = self.indice_combo(&id, &opcoes).unwrap_or(0);
        self.ui.combo_aberto = Some(id.clone());
        APLICAR_COMBO.with(|a| *a.borrow_mut() = Some(Box::new(ao_escolher)));
        let mut origem = POINT { x: rect.left, y: rect.top };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(self.hwnd, &mut origem);
        }
        let rect_tela = RECT {
            left: origem.x,
            top: origem.y,
            right: origem.x + largura_ret(rect),
            bottom: origem.y + altura_ret(rect),
        };
        let escala = self.escala;
        let fonte = self.tela.as_ref().map(|t| t.fontes.pegar(Fonte::Dez)).unwrap_or_default();
        super::combo::abrir(self.hwnd, super::combo::AlvoCombo::Item(id), opcoes, selecionado, rect_tela, escala, fonte);
    }

    /// Retângulo de um item na tela (coordenadas da janela).
    fn item_em_tela(&self, id: &Id) -> Option<(Id, RECT)> {
        let Some(layout) = &self.layout else {
            return None;
        };
        let item = layout.itens.iter().find(|i| i.id == *id)?;
        let regiao = layout.regioes.get(item.regiao)?;
        let viewport = self.viewport_tela(regiao);
        Some((id.clone(), deslocar(item.ret, viewport.left, viewport.top - regiao.offset)))
    }

    fn indice_combo(&self, id: &Id, opcoes: &[String]) -> Option<usize> {
        let Some((_, especie)) = self.layout.as_ref().and_then(|l| l.itens.iter().find(|i| i.id == *id).map(|i| (i.id.clone(), i.especie.clone()))) else {
            return None;
        };
        let Especie::Combo { texto, .. } = especie else {
            return None;
        };
        opcoes.iter().position(|o| *o == texto)
    }

    /// O popup devolveu a escolha: aplica no item ou no combo do diálogo.
    pub(crate) fn combo_escolheu(&mut self, _indice: usize) {
        self.ui.combo_aberto = None;
        let aplicar = APLICAR_COMBO.with(|a| a.borrow_mut().take());
        let Some(aplicar) = aplicar else {
            return;
        };
        let Some(opcao) = super::combo::ultima_escolha() else {
            return;
        };
        aplicar(self, opcao);
        self.layout_sujo = true;
        self.despertar();
    }

    // ---- ativar / desativar o foco ---------------------------------

    /// Botão, bandeja e Ctrl+Alt+F: confirma o que vai fechar e ativa.
    pub(crate) fn alternar_foco(&mut self) {
        if self.ponte.foco_ativo {
            self.ponte.desativar_foco();
            self.sincronizar_bandeira();
            self.mostrar_pendentes_valvula();
            self.layout_sujo = true;
            self.despertar();
            return;
        }
        match self.ponte.o_que_vai_fechar_grupos() {
            Ok(grupos) => {
                if !grupos.is_empty() {
                    let mut nomes = String::new();
                    for (nome, _, _) in grupos.iter().take(25) {
                        nomes.push_str(&format!("- {nome}\n"));
                    }
                    if grupos.len() > 25 {
                        nomes.push_str(&format!("... e mais {}\n", grupos.len() - 25));
                    }
                    let mut aviso = String::new();
                    for (nome, com_dono, orfa) in &grupos {
                        if *com_dono {
                            aviso.push_str(&format!("\nAviso: {nome} fecha junto com o aplicativo principal, nunca sozinho com ele aberto."));
                        } else if *orfa {
                            aviso.push_str(&format!("\nAviso: {nome} está sem aplicativo principal aberto e fecha sozinho."));
                        }
                    }
                    let texto = format!("Fechar estes aplicativos?\n\n{nomes}{aviso}\n\nQuem tiver trabalho não salvo vai pedir para salvar antes.");
                    if !perguntar_sim_nao(self.hwnd, "Ativar foco", &texto) {
                        self.despertar();
                        return;
                    }
                }
                // Fechamento educado fora da thread da janela, igual ao
                // worker do Python: a janela continua viva e pintando.
                match self.ponte.preparar_ativacao() {
                    Ok(plano) => {
                        self.ativando = true;
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.ativacao_rx = Some(rx);
                        std::thread::spawn(move || {
                            let fechados = plano.executar_fechamento();
                            let _ = tx.send((plano, fechados));
                        });
                    }
                    Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                }
            }
            Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
        }
        self.layout_sujo = true;
        self.despertar();
    }

    pub(crate) fn sincronizar_bandeira(&mut self) {
        if self.foco_na_bandeja != self.ponte.foco_ativo {
            self.foco_na_bandeja = self.ponte.foco_ativo;
            if let Some(bandeja) = &self.bandeja {
                bandeja.definir_foco_ativo(self.ponte.foco_ativo);
            }
        }
    }

    /// Fechar no X: vai para os ícones ocultos (padrão) ou sai de verdade.
    pub(crate) fn fechar(&mut self) {
        let (_, fechar_ocultos) = self.ponte.comportamento_janela();
        if fechar_ocultos {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        } else {
            self.sair_de_verdade();
        }
    }

    pub(crate) fn sair_de_verdade(&mut self) {
        if self.ponte.foco_ativo && !perguntar_sim_nao(self.hwnd, "Modo Foco", "O foco está ativo. Desativar o foco, restaurando tudo, e sair?") {
            return;
        }
        if self.ponte.foco_ativo {
            self.ponte.desativar_foco();
        }
        self.ponte.encerrar();
        self.sair = true;
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    // ---- assistente e atalho de mesa --------------------------------

    /// Assistente desta abertura; durante o foco ele espera.
    pub(crate) fn garantir_assistente(&mut self) {
        if self.assistente_concluido || self.cartao.is_some() || self.ponte.foco_ativo {
            return;
        }
        let itens = self.ponte.itens_assistente();
        if itens.is_empty() {
            self.assistente_concluido = true;
        } else {
            self.aba = ABAS.iter().position(|n| *n == itens[0].aba).unwrap_or(self.aba);
            self.cartao = Some(Cartao::Assistente { itens, indice: 0 });
            self.ui.foco = Some(Id::CartaoContinuar);
            self.layout_sujo = true;
        }
    }

    fn assistente_avancar(&mut self) {
        if let Some(Cartao::Assistente { itens, indice }) = &mut self.cartao {
            match proximo_item_assistente(itens.len(), *indice) {
                Some(proximo) => {
                    *indice = proximo;
                    self.aba_para_assistente();
                }
                None => self.encerrar_assistente(),
            }
        }
    }

    fn assistente_pular_aba(&mut self) {
        if let Some(Cartao::Assistente { itens, indice }) = &mut self.cartao {
            match pular_aba_assistente(itens, *indice) {
                Some(proximo) => {
                    *indice = proximo;
                    self.aba_para_assistente();
                }
                None => self.encerrar_assistente(),
            }
        }
    }

    fn aba_para_assistente(&mut self) {
        if let Some(Cartao::Assistente { itens, indice }) = &self.cartao {
            if let Some(etapa) = itens.get(*indice) {
                self.aba = ABAS.iter().position(|n| *n == etapa.aba).unwrap_or(self.aba);
            }
        }
        self.layout_sujo = true;
    }

    pub(crate) fn encerrar_assistente(&mut self) {
        if let Some(Cartao::Assistente { itens, .. }) = self.cartao.take() {
            self.ponte.concluir_assistente(&itens);
        }
        self.assistente_concluido = true;
        self.ui.foco = None;
        self.despertar();
    }

    /// Resposta do cartão do atalho: "sim", "nao" ou "nunca".
    pub(crate) fn responder_atalho(&mut self, resposta: &str) {
        if self.cartao.is_none() {
            return;
        }
        if matches!(self.cartao, Some(Cartao::Atalho)) {
            self.cartao = None;
            self.atalho_respondido = true;
            match resposta {
                "sim" => {
                    if !self.ponte.criar_atalho() {
                        mensagem(self.hwnd, "Modo Foco", "Não consegui criar o atalho agora.");
                    }
                }
                "nunca" => self.ponte.definir_nao_perguntar_atalho(),
                _ => {}
            }
        }
        self.ui.foco = None;
        self.despertar();
    }

    pub(crate) fn pergunta_atalho_pendente(&self) -> bool {
        self.assistente_concluido
            && !self.atalho_respondido
            && !self.ponte.nao_perguntar_atalho()
            && !self.ponte.atalho_existe()
    }

    // ---- cópias antigas ----------------------------------------------

    fn copias_antigas_pendentes(&mut self) -> Vec<String> {
        if !self.assistente_concluido || self.pergunta_atalho_pendente() || self.copias_respondidas || self.ponte.foco_ativo {
            return Vec::new();
        }
        if self.copias_cache.is_none() {
            self.copias_cache = Some(self.ponte.copias_antigas_pendentes());
        }
        self.copias_cache.clone().unwrap_or_default()
    }

    /// Pop-up da migração: cópias antigas na pasta do aplicativo.
    pub(crate) fn oferecer_limpeza_copias_antigas(&mut self, manual: bool) {
        if self.ponte.foco_ativo {
            if manual {
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    "O foco está ativo, então não vou mexer nisso agora. Desative o foco e tente de novo; seus perfis já estão no lugar novo.",
                );
            }
            self.despertar();
            return;
        }
        let nomes = self.ponte.copias_antigas_pendentes();
        if nomes.is_empty() {
            if manual {
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    "Nenhuma cópia antiga na pasta do aplicativo. A pasta já está limpa e seus perfis moram na pasta de dados do usuário do Windows.",
                );
            }
            self.copias_respondidas = true;
            self.despertar();
            return;
        }
        self.copias_respondidas = true;
        self.copias_cache = None;
        let amigaveis = nomes.iter().map(|n| nome_dado_amigavel(n)).collect::<Vec<_>>().join(", ");
        let resultado = abrir(
            self.hwnd,
            Spec {
                titulo: "Modo Foco".to_string(),
                linhas: vec![
                    Linha::Titulo("Seus perfis mudaram de casa".to_string()),
                    Linha::Paragrafo(format!(
                        "Perfis e configurações agora moram na pasta de dados do usuário do Windows. Atualizar o Modo Foco \
                         não apaga mais perfil nenhum.\n\nNa pasta do aplicativo ficaram cópias antigas que não são mais usadas: \
                         {amigaveis}. Quer excluir essas cópias para deixar a pasta limpa? Elas vão para a Lixeira, dá para recuperar."
                    )),
                    Linha::Nota("Se manter, não pergunto de novo. Dá para limpar depois em Configurações.".to_string()),
                ],
                botoes: vec![
                    BotaoDlg::novo("Excluir cópias antigas", EstiloBotao::Primario),
                    BotaoDlg::novo("Manter por enquanto", EstiloBotao::Secundario),
                ],
                padrao: 0,
                cancelar: Some(1),
                largura: 440,
                titulo_vermelho: false,
                sincronizar_oferta: false,
                ligadas: Vec::new(),
                exigir_marcado: false,
                acoes: Vec::new(),
            },
        );
        if resultado.map(|r| r.botao == 0).unwrap_or(false) {
            if !self.ponte.excluir_copias_antigas() {
                aviso(self.hwnd, "Modo Foco", "Não consegui mandar as cópias antigas para a Lixeira.");
            } else {
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    "Pronto: as cópias antigas foram para a Lixeira e a pasta do aplicativo ficou limpa.\n\nSeus perfis continuam como estavam, no lugar novo. Se mudar de ideia, dá para recuperar da Lixeira.",
                );
            }
        } else {
            self.ponte.manter_copias_antigas();
        }
        self.despertar();
    }

    // ---- limpar e desinstalar ----------------------------------------

    fn limpar_dados(&mut self) {
        if self.ponte.foco_ativo {
            mensagem(self.hwnd, "Modo Foco", "O foco está ativo, então não vou limpar nada agora. Desative o foco e tente de novo.");
            self.despertar();
            return;
        }
        if !confirmar_destrutivo(
            self.hwnd,
            "Limpar perfis e configurações",
            "Isto apaga só os perfis e as configurações, mandando para a Lixeira, e deixa o Modo Foco como novo, igual à \
             primeira abertura.\n\nO aplicativo continua instalado: peças, atalhos e executável ficam no lugar. Para tirar o \
             Modo Foco de vez, cancele e use Desinstalar o Modo Foco.",
            "Limpar",
        ) {
            self.despertar();
            return;
        }
        match self.ponte.limpar_dados() {
            Err(erro) => aviso(self.hwnd, "Modo Foco", &erro),
            Ok(()) => {
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    "Pronto, perfis e configurações foram para a Lixeira e o aplicativo continua instalado. Vou fechar agora; \
                     abrir de novo é como a primeira vez.",
                );
                self.sair = true;
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
        self.despertar();
    }

    fn desinstalar(&mut self) {
        if self.ponte.foco_ativo {
            mensagem(self.hwnd, "Modo Foco", "O foco está ativo, então não vou desinstalar nada agora. Desate o foco e tente de novo.");
            self.despertar();
            return;
        }
        if !confirmar_destrutivo(
            self.hwnd,
            "Desinstalar o Modo Foco",
            "Isto desinstala o Modo Foco de verdade: remove as peças internas, os atalhos, os perfis e as configurações. \
             Tudo vai para a Lixeira, dá para recuperar.\n\nO executável visível sai junto depois que o aplicativo fechar. \
             Se quiser só começar do zero sem desinstalar, cancele e use Limpar perfis e configurações.",
            "Desinstalar",
        ) {
            self.despertar();
            return;
        }
        match self.ponte.desinstalar() {
            Err(erro) => aviso(self.hwnd, "Modo Foco", &erro),
            Ok(()) => {
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    "Pronto. Vou fechar o Modo Foco e as peças internas e o executável vão para a Lixeira logo em seguida. \
                     Perfis e configurações já foram para lá e dá para recuperar se mudar de ideia.",
                );
                self.sair = true;
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
        self.despertar();
    }

    // ---- exportar e importar ------------------------------------------

    fn exportar_perfis(&mut self, tipo_inicial: &str) {
        let perfis_foco = self.ponte.nomes_perfis();
        let perfis_prio = self.ponte.nomes_prioridade();
        let foco_atual = self.ponte.perfil_atual.clone();
        let prio_atual = self.ponte.prioridade_selecionada();
        let mut linhas = Vec::new();
        let mut ordem: Vec<(String, String)> = Vec::new();
        linhas.push(Linha::Nota("Perfis de foco".to_string()));
        for nome in &perfis_foco {
            let marcado = tipo_inicial == "foco" && *nome == foco_atual;
            linhas.push(Linha::Caixa {
                texto: format!("{} — perfil de foco", nome_exibicao(nome, 44)),
                marcado,
            });
            ordem.push(("foco".to_string(), nome.clone()));
        }
        linhas.push(Linha::Nota("Perfis de prioridade".to_string()));
        for nome in &perfis_prio {
            let marcado = tipo_inicial == "prioridade" && *nome == prio_atual;
            linhas.push(Linha::Caixa {
                texto: format!("{} — perfil de prioridade", nome_exibicao(nome, 44)),
                marcado,
            });
            ordem.push(("prioridade".to_string(), nome.clone()));
        }
        linhas.push(Linha::Caixa {
            texto: "Juntar os perfis marcados num arquivo só".to_string(),
            marcado: true,
        });
        linhas.push(Linha::Nota(
            "Marcado: um arquivo com todos, para mandar tudo junto para um amigo. Desmarcado: um arquivo para cada perfil, \
             para mandar separado."
                .to_string(),
        ));
        let n_perfis = ordem.len();
        let resultado = abrir(
            self.hwnd,
            Spec {
                titulo: "Exportar perfis".to_string(),
                linhas,
                botoes: vec![
                    BotaoDlg::novo("Marcar todos", EstiloBotao::Secundario),
                    BotaoDlg::novo("Desmarcar todos", EstiloBotao::Secundario),
                    BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
                    BotaoDlg::novo("Exportar", EstiloBotao::Primario),
                ],
                padrao: 3,
                cancelar: Some(2),
                largura: 540,
                titulo_vermelho: false,
                sincronizar_oferta: false,
                ligadas: Vec::new(),
                exigir_marcado: true,
                acoes: vec![AcaoBotao::MarcarTodos, AcaoBotao::DesmarcarTodos, AcaoBotao::Fechar, AcaoBotao::Fechar],
            },
        );
        let Some(resultado) = resultado else {
            self.despertar();
            return;
        };
        if resultado.botao != 3 {
            self.despertar();
            return;
        }
        let marcados: Vec<(String, String)> = ordem
            .iter()
            .enumerate()
            .filter(|(i, _)| resultado.caixas.get(*i).copied().unwrap_or(false))
            .map(|(_, (t, n))| (t.clone(), n.clone()))
            .collect();
        let juntar = resultado.caixas.get(n_perfis).copied().unwrap_or(true);
        if marcados.is_empty() {
            mensagem(self.hwnd, "Modo Foco", "Marque pelo menos um perfil para exportar.");
            self.despertar();
            return;
        }
        let quantidade = marcados.len();
        let rotulo_quantidade = if quantidade == 1 { "1 perfil".to_string() } else { format!("{quantidade} perfis") };
        if juntar {
            let Some(caminho) = dialogo_salvar_arquivo(self.hwnd, "Exportar perfis juntos", "modo-foco-perfis.json") else {
                self.despertar();
                return;
            };
            let pasta = caminho.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            match self.ponte.exportar(&marcados, true, &pasta, false) {
                Ok(_) => mensagem(
                    self.hwnd,
                    "Modo Foco",
                    &format!("{rotulo_quantidade} exportado(s) num arquivo só.\nÉ só mandar o arquivo para quem quiser usar."),
                ),
                Err(erro) => mensagem_erro(self.hwnd, "Modo Foco", &erro),
            }
        } else {
            let Some(pasta) = dialogo_pasta(self.hwnd, "Escolher a pasta dos arquivos de perfil") else {
                self.despertar();
                return;
            };
            let existentes: Vec<String> = std::fs::read_dir(&pasta)
                .map(|itens| itens.filter_map(|i| i.ok()).map(|i| i.file_name().to_string_lossy().to_string()).collect())
                .unwrap_or_default();
            let mut conflitos: Vec<String> = Vec::new();
            for (tipo, nome) in &marcados {
                let arquivo = nome_arquivo_perfil(tipo, nome);
                if existentes.iter().any(|e| e.eq_ignore_ascii_case(&arquivo)) {
                    conflitos.push(arquivo);
                }
            }
            let mut substituir = false;
            if !conflitos.is_empty() {
                let lista: Vec<String> = conflitos.iter().take(5).map(|c| format!("- {c}")).collect();
                let extra = if conflitos.len() > 5 { format!("\n... e mais {}", conflitos.len() - 5) } else { String::new() };
                let escolha = abrir(
                    self.hwnd,
                    Spec {
                        titulo: "Arquivo com esse nome já existe".to_string(),
                        linhas: vec![
                            Linha::Lista(lista),
                            Linha::Paragrafo(format!(
                                "Na pasta escolhida já existe arquivo com o mesmo nome.{extra}\nSubstituir troca o arquivo \
                                 antigo pelo novo. Guardar os dois salva o novo com nome ajustado, sem apagar nada."
                            )),
                        ],
                        botoes: vec![
                            BotaoDlg::novo("Substituir arquivos", EstiloBotao::Primario),
                            BotaoDlg::novo("Guardar os dois", EstiloBotao::Secundario),
                            BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
                        ],
                        padrao: 0,
                        cancelar: Some(2),
                        largura: 440,
                        titulo_vermelho: false,
                        sincronizar_oferta: false,
                        ligadas: Vec::new(),
                        exigir_marcado: false,
                        acoes: vec![AcaoBotao::Fechar; 3],
                    },
                );
                match escolha.map(|r| r.botao) {
                    Some(0) => substituir = true,
                    Some(1) => {}
                    _ => {
                        self.despertar();
                        return;
                    }
                }
            }
            match self.ponte.exportar(&marcados, false, &pasta, substituir) {
                Ok(criados) => {
                    let ajustados: Vec<String> = criados
                        .iter()
                        .filter_map(|c| c.file_name().map(|f| f.to_string_lossy().to_string()))
                        .filter(|n| !marcados.iter().any(|(t, nm)| nome_arquivo_perfil(t, nm) == *n))
                        .collect();
                    let aviso = if ajustados.is_empty() {
                        String::new()
                    } else {
                        format!("\nAlguns nomes foram ajustados para não sobrescrever arquivo existente: {}.", ajustados[..ajustados.len().min(5)].join(", "))
                    };
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        &format!(
                            "{rotulo_quantidade} exportado(s), um arquivo para cada perfil, na pasta escolhida.{aviso}\nÉ só mandar \
                             cada arquivo para quem quiser usar."
                        ),
                    );
                }
                Err(erro) => mensagem_erro(self.hwnd, "Modo Foco", &erro),
            }
        }
        self.despertar();
    }

    fn importar_perfis(&mut self) {
        if self.ponte.foco_ativo {
            mensagem(self.hwnd, "Modo Foco", "Desative o foco para importar perfil: importar no meio trocaria o perfil da tela sem trocar o que a vigilância está usando.");
            self.despertar();
            return;
        }
        let Some(caminho) = dialogo_abrir_arquivo(self.hwnd) else {
            self.despertar();
            return;
        };
        let exportacoes = match self.ponte.validar_importacao_arquivo(&caminho) {
            Ok(e) => e,
            Err(erro) => {
                mensagem_erro(self.hwnd, "Modo Foco", &erro);
                self.despertar();
                return;
            }
        };
        let lote = exportacoes.len() > 1;
        let mut substituicoes = Vec::new();
        for exportacao in &exportacoes {
            let tipo = exportacao.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
            let nome = exportacao.get("nome").and_then(|v| v.as_str()).unwrap_or("");
            let existe = if tipo == "foco" {
                self.ponte.nomes_perfis().iter().any(|n| n == nome)
            } else {
                self.ponte.nomes_prioridade().iter().any(|n| n == nome)
            };
            let mut substituir = false;
            if existe {
                let rotulo = if tipo == "foco" { "perfil de foco" } else { "perfil de prioridade" };
                let aviso_lote = if lote { "\nCancelar cancela a importação inteira: nenhum perfil do arquivo entra." } else { "" };
                let escolha = abrir(
                    self.hwnd,
                    Spec {
                        titulo: "Perfil com esse nome já existe".to_string(),
                        linhas: vec![Linha::Paragrafo(format!(
                            "Já existe um {rotulo} chamado '{}'.\nSubstituir troca o conteúdo e os vínculos dele pelos do arquivo. \
                             Guardar os dois mantém o seu e importa o novo com nome ajustado.{aviso_lote}",
                            nome_exibicao(nome, NOME_PERFIL_LIMITE_MENSAGEM)
                        ))],
                        botoes: vec![
                            BotaoDlg::novo("Substituir", EstiloBotao::Primario),
                            BotaoDlg::novo("Guardar os dois", EstiloBotao::Secundario),
                            BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
                        ],
                        padrao: 0,
                        cancelar: Some(2),
                        largura: 420,
                        titulo_vermelho: false,
                        sincronizar_oferta: false,
                        ligadas: Vec::new(),
                        exigir_marcado: false,
                        acoes: vec![AcaoBotao::Fechar; 3],
                    },
                );
                match escolha.map(|r| r.botao) {
                    Some(0) => substituir = true,
                    Some(1) => {}
                    _ => {
                        self.despertar();
                        return;
                    }
                }
            }
            substituicoes.push(substituir);
        }
        self.ponte.aplicar_importacao(&exportacoes, &substituicoes);
        self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
        self.reiniciar_marcao_prioridade();
        self.atualizar_listas();
        let mut descricoes = Vec::new();
        for exportacao in &exportacoes {
            let tipo = exportacao.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
            let nome = exportacao.get("nome").and_then(|v| v.as_str()).unwrap_or("");
            let rotulo = if tipo == "foco" { "perfil de foco" } else { "perfil de prioridade" };
            descricoes.push(format!("{rotulo} '{}'", nome_exibicao(nome, NOME_PERFIL_LIMITE_MENSAGEM)));
        }
        let mensagem_final = if descricoes.len() == 1 {
            let mut d = descricoes[0].clone();
            if let Some(c) = d.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            format!("{d} importado e já selecionado.")
        } else {
            let mostrados: Vec<String> = descricoes.iter().take(10).map(|d| format!("- {d}")).collect();
            let extra = if descricoes.len() > 10 { format!("\n... e mais {}", descricoes.len() - 10) } else { String::new() };
            format!("{} perfis importados e já selecionados:\n{}{}", descricoes.len(), mostrados.join("\n"), extra)
        };
        mensagem(self.hwnd, "Modo Foco", &mensagem_final);
        self.despertar();
    }

    // ---- atualização ---------------------------------------------------

    pub(crate) fn conferir_atualizacao(&mut self, abertura: bool) {
        self.atualizacao_abertura = abertura;
        self.ultima_conferencia = crate::ponte::agora_epoch();
        let (tx, rx) = std::sync::mpsc::channel();
        self.atualizacao_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(atualizacao::conferir());
        });
    }

    fn receber_atualizacao(&mut self, disponivel: AtualizacaoDisponivel) {
        if version_parts(&disponivel.versao) <= version_parts(VERSAO) {
            return;
        }
        if !self.atualizacao_abertura && update_silenced(&self.ponte.config, &disponivel.versao) {
            return;
        }
        self.atualizacao_disponivel = Some(disponivel);
        self.despertar();
    }

    /// Oferece a atualização quando não há foco nem cartão na frente.
    fn oferecer_atualizacao(&mut self) {
        if self.ponte.foco_ativo || self.modal_aberto() || self.cartao.is_some() || self.ponte.atualizando {
            return;
        }
        let Some(disponivel) = self.atualizacao_disponivel.clone() else {
            return;
        };
        if version_parts(&disponivel.versao) <= version_parts(VERSAO) {
            self.atualizacao_disponivel = None;
            return;
        }
        let texto = format!(
            "Saiu a versão {} do Modo Foco (a sua é a {}).\nAtualizar agora? Seus perfis ficam como estão.",
            disponivel.versao, VERSAO
        );
        let aceitar = if self.atualizacao_abertura {
            // Abrindo: sempre pergunta, sem "não perguntar mais".
            perguntar_sim_nao(self.hwnd, "Modo Foco", &texto)
        } else {
            let escolha = abrir(
                self.hwnd,
                Spec {
                    titulo: "Modo Foco".to_string(),
                    linhas: vec![Linha::Paragrafo(texto.clone())],
                    botoes: vec![
                        BotaoDlg::novo("Sim", EstiloBotao::Primario),
                        BotaoDlg::novo("Não", EstiloBotao::Secundario),
                        BotaoDlg::novo("Não perguntar mais desta versão", EstiloBotao::Secundario),
                    ],
                    padrao: 0,
                    cancelar: Some(1),
                    largura: 440,
                    titulo_vermelho: false,
                    sincronizar_oferta: false,
                    ligadas: Vec::new(),
                    exigir_marcado: false,
                    acoes: vec![AcaoBotao::Fechar; 3],
                },
            )
            .map(|r| r.botao)
            .unwrap_or(1);
            match escolha {
                0 => true,
                2 => {
                    self.ponte.silenciar_atualizacao(&disponivel.versao);
                    self.atualizacao_disponivel = None;
                    false
                }
                _ => false,
            }
        };
        self.atualizacao_abertura = false;
        self.atualizacao_disponivel = None;
        if aceitar {
            self.aplicar_atualizacao(&disponivel);
        } else {
            self.despertar();
        }
    }

    fn aplicar_atualizacao(&mut self, disponivel: &AtualizacaoDisponivel) {
        if self.ponte.foco_ativo {
            mensagem(self.hwnd, "Modo Foco", "Desative o foco para atualizar.");
            return;
        }
        self.ponte.atualizando = true;
        self.ponte
            .registrar("Baixando a atualização. O Modo Foco fecha e reabre sozinho na versão nova.");
        match atualizacao::baixar_e_trocar(disponivel) {
            Ok(()) => {
                self.ponte.saiu = true;
                self.sair = true;
            }
            Err(erro) => {
                self.ponte.atualizando = false;
                mensagem(self.hwnd, "Modo Foco", &erro);
            }
        }
    }

    // ---- ofertas e avisos da válvula ----------------------------------

    /// Aplicativo vinculado (ou jogo conhecido) abriu: pergunta o perfil.
    fn oferecer(&mut self, oferta: &Oferta) {
        self.mostrar();
        if oferta.jogo {
            // Jogo abriu e a opção está ligada: mesma confirmação de sempre.
            self.alternar_foco();
            return;
        }
        let nomes = self.ponte.nomes_perfis();
        let mapa = mapa_exibicao(&nomes, 30);
        let selecionado_foco = mapa
            .iter()
            .position(|(_, completo)| **completo == oferta.perfil)
            .unwrap_or(0);
        let mut opcoes_prio = vec!["Nenhum".to_string()];
        opcoes_prio.extend(self.ponte.nomes_prioridade());
        let ligadas: Vec<(String, Vec<String>)> = nomes
            .iter()
            .map(|n| (n.clone(), crate::ponte::prioridades_do_perfil(&self.ponte.dados_prioridade, n)))
            .collect();
        let ligada = crate::ponte::prioridades_do_perfil(&self.ponte.dados_prioridade, &oferta.perfil);
        let selecionado_prio = ligada.first().and_then(|l| opcoes_prio.iter().position(|o| o == l)).unwrap_or(0);
        let resultado = abrir(
            self.hwnd,
            Spec {
                titulo: "Aplicativo vinculado abriu".to_string(),
                linhas: vec![
                    Linha::Paragrafo(format!(
                        "{} abriu. Quer ativar o foco com qual perfil? O perfil de prioridade ligado a ele vem marcado junto, \
                         e dá para trocar.",
                        oferta.aplicativo
                    )),
                    Linha::Combo {
                        rotulo: "Perfil de foco:".to_string(),
                        opcoes: mapa.keys().cloned().collect(),
                        selecionado: selecionado_foco,
                    },
                    Linha::Combo {
                        rotulo: "Perfil de prioridade:".to_string(),
                        opcoes: opcoes_prio.clone(),
                        selecionado: selecionado_prio,
                    },
                ],
                botoes: vec![
                    BotaoDlg::novo("Ativar com este perfil", EstiloBotao::Primario),
                    BotaoDlg::novo("Agora não", EstiloBotao::Secundario),
                ],
                padrao: 0,
                cancelar: Some(1),
                largura: 440,
                titulo_vermelho: false,
                sincronizar_oferta: true,
                ligadas,
                exigir_marcado: false,
                acoes: vec![AcaoBotao::Fechar; 2],
            },
        );
        if resultado.as_ref().map(|r| r.botao == 0).unwrap_or(false) {
            let Some(r) = resultado else {
                self.despertar();
                return;
            };
            let perfil = mapa
                .keys()
                .nth(r.combos.first().copied().unwrap_or(0))
                .and_then(|e| mapa.get(e).cloned())
                .unwrap_or_else(|| oferta.perfil.clone());
            let prioridade = r
                .combos
                .get(1)
                .copied()
                .unwrap_or(0)
                .checked_sub(1)
                .and_then(|i| self.ponte.nomes_prioridade().get(i).cloned());
            let aceita = Oferta {
                aplicativo: oferta.aplicativo.clone(),
                perfil,
                prioridade,
                jogo: false,
            };
            if let Err(erro) = self.ponte.aceitar_oferta(&aceita) {
                mensagem(self.hwnd, "Modo Foco", &erro);
            }
            self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
            self.sincronizar_bandeira();
        }
        self.layout_sujo = true;
        self.despertar();
    }

    /// Aviso da válvula que esperou o foco desligar (nunca rouba a tela).
    pub(crate) fn mostrar_pendentes_valvula(&mut self) {
        if self.ponte.foco_ativo || self.modal_aberto() || self.cartao.is_some() {
            return;
        }
        let pendentes = self.ponte.tomar_pendentes();
        if pendentes.is_empty() {
            return;
        }
        mensagem(
            self.hwnd,
            "Válvula de escape",
            &format!("A válvula de escape deixou este aviso para você:\n\n{}", pendentes.join("\n\n")),
        );
        self.despertar();
    }

    // ---- listas, RAM, limitador, válvula ------------------------------

    /// Lista da aba Foco e da Prioridade, num snapshot cada; só redesenha
    /// se algo mudou (a lista não pisca nem pula).
    pub(crate) fn atualizar_listas(&mut self) {
        let foto = self.ponte.fotografar_lista();
        let mut assinatura = format!("{:?}", foto.linhas.iter().map(|l| (&l.lower, l.partes, l.janela, (l.memoria_mb / 50.0) as i32, &l.filhos, l.marcado, l.travado)).collect::<Vec<_>>());
        assinatura.push_str(&format!("{:?}", (foto.oculto_mb / 50.0) as i32));
        let foto_processos_cache = (foto.processos.clone(), foto.meu_pid, foto.pai_pid);
        if assinatura != self.assinatura_lista || self.foto.is_none() {
            self.assinatura_lista = assinatura;
            self.foto = Some(foto);
            self.layout_sujo = true;
        }
        self.atualizar_prioridade(&foto_processos_cache);
    }

    /// Lista da aba Prioridade: só aplicativo conhecido (lista fechada),
    /// fora o próprio Modo Foco; ordem por memória.
    fn atualizar_prioridade(&mut self, foto: &(Vec<modo_foco_core::types::Processo>, u32, u32)) {
        // Mesma leitura da lista do Foco: sem segunda foto de processos.
        let (processos, meu_pid, pai_pid) = (&foto.0, foto.1, foto.2);
        let mut grupos: BTreeMap<String, LinhaPrioridadeTmp> = BTreeMap::new();
        for processo in processos {
            if processo.pid == meu_pid || processo.pid == pai_pid {
                continue;
            }
            let conhecido = CLOSEABLE.iter().any(|c| *c == processo.lower);
            if !conhecido || PROTECTED.iter().any(|p| *p == processo.lower) {
                continue;
            }
            let grupo = grupos.entry(processo.lower.clone()).or_insert_with(|| LinhaPrioridadeTmp {
                nome: processo.name.clone(),
                lower: processo.lower.clone(),
                caminho: processo.path.clone(),
                memoria: 0,
                partes: 0,
            });
            grupo.memoria += processo.memory;
            grupo.partes += 1;
        }
        let mut linhas: Vec<super::paginas::LinhaPrioridade> = grupos
            .into_values()
            .map(|g| super::paginas::LinhaPrioridade {
                nome: g.nome,
                editora: if g.caminho.is_empty() { String::new() } else { modo_foco_win::editora_de(&g.caminho) },
                lower: g.lower,
                memoria_mb: g.memoria as f64 / (1024.0 * 1024.0),
                partes: g.partes,
            })
            .collect();
        linhas.sort_by(|a, b| b.memoria_mb.partial_cmp(&a.memoria_mb).unwrap_or(std::cmp::Ordering::Equal));
        let assinatura = linhas.iter().map(|l| format!("{}:{}:{}:{}", l.lower, l.editora, l.partes, l.memoria_mb as i64)).collect::<Vec<_>>().join("|");
        if assinatura != self.assinatura_prioridade {
            self.assinatura_prioridade = assinatura;
            let conhecidos: BTreeSet<String> = linhas.iter().map(|l| l.lower.clone()).collect();
            // Quem sumiu da lista sai das marcações; quem ficou mantém.
            self.ui.prioridade_marcados.retain(|k, _| conhecidos.contains(k));
            self.ui.prioridade_niveis.retain(|k, _| conhecidos.contains(k));
            for linha in &linhas {
                self.ui.prioridade_marcados.entry(linha.lower.clone()).or_insert(false);
                self.ui.prioridade_niveis.entry(linha.lower.clone()).or_insert_with(|| "Alta".to_string());
            }
            self.prioridade = linhas;
            self.layout_sujo = true;
        }
    }

    pub(crate) fn atualizar_ram(&mut self) {
        let ram = self.ponte.ram_status();
        if ram != self.ram {
            self.ram = ram;
            self.layout_sujo = true;
            self.despertar();
        }
    }

    pub(crate) fn atualizar_cpu(&mut self) {
        let linhas = linhas_status_cpu(
            &self.ponte.limitados_status,
            &self.ponte.desistidos,
            self.ponte.foco_ativo,
            self.ponte.limitador_ligado(),
            &self.ponte.erro_limitador,
            &self.ponte.limitados_historico,
        );
        if linhas != self.cpu_linhas {
            self.cpu_linhas = linhas;
            self.layout_sujo = true;
        }
        let registro = linhas_registro_valvula(&self.ponte.config);
        if registro != self.valvula_registro {
            self.valvula_registro = registro;
            self.layout_sujo = true;
        }
    }

    // ---- timer (250 ms) --------------------------------------------------

    pub(crate) fn tick(&mut self) {
        if self.em_tick {
            return;
        }
        self.em_tick = true;
        self.ticks += 1;
        if matches!(self.ticks, 1 | 2 | 4 | 6 | 8 | 16 | 32) {
            diagnostico("tick", &format!("{} entrada", self.ticks));
        }
        if let Some(rx) = &self.ativacao_rx {
            if let Ok((plano, fechados)) = rx.try_recv() {
                self.ativacao_rx = None;
                self.ativando = false;
                self.ponte.concluir_ativacao(plano, fechados);
                self.sincronizar_bandeira();
                self.layout_sujo = true;
            }
        }
        if self.ponte.processar_eventos() {
            self.layout_sujo = true;
            self.sincronizar_campos();
            self.sincronizar_bandeira();
        }
        // Bandeira e atalho global.
        let mut eventos = Vec::new();
        for rx in &self.eventos_bandeja {
            while let Ok(e) = rx.try_recv() {
                eventos.push(e);
            }
        }
        for evento in eventos {
            if self.modal_aberto() && matches!(evento, EventoBandeja::AlternarFoco | EventoBandeja::Sair) {
                continue; // caixa nativa aberta: não empilha outra pergunta
            }
            match evento {
                EventoBandeja::Abrir => self.mostrar(),
                EventoBandeja::Configuracoes => {
                    self.mostrar();
                    self.aba = ABAS.iter().position(|a| *a == "Configurações").unwrap_or(self.aba);
                    self.layout_sujo = true;
                }
                EventoBandeja::AlternarFoco => self.alternar_foco(),
                EventoBandeja::Sair => self.sair_de_verdade(),
            }
        }
        // Segunda instância pediu para mostrar a janela.
        let sinal = self.ponte.pasta_dados.join("mostrar-janela.txt");
        if sinal.exists() {
            let _ = std::fs::remove_file(&sinal);
            self.mostrar();
        }
        // Aviso da pasta de dados (migração), como o Python (400 ms).
        if self.ticks == 2 {
            if let Some(aviso) = self.ponte.aviso_pasta.clone() {
                mensagem(self.hwnd, "Modo Foco", &aviso);
            }
        }
        // Atualização conferida em thread.
        if let Some(rx) = &self.atualizacao_rx {
            if let Ok(resultado) = rx.try_recv() {
                self.atualizacao_rx = None;
                if let Some(disponivel) = resultado {
                    self.receber_atualizacao(disponivel);
                }
            }
        }
        if !self.ponte.foco_ativo
            && !self.ponte.atualizando
            && self.atualizacao_rx.is_none()
            && self.ponte.config_bool("perguntar_atualizacao_aberto", true)
            && self.ticks % 240 == 0
            && update_due(self.ultima_conferencia, crate::ponte::agora_epoch(), update_interval_minutes(&self.ponte.config))
        {
            self.conferir_atualizacao(false);
        }
        // Cartões de abertura, um de cada vez: assistente (900 ms), atalho
        // (1400 ms), cópias antigas (1900 ms).
        if self.ticks >= 4 && !self.assistente_concluido && self.cartao.is_none() && !self.modal_aberto() {
            self.garantir_assistente();
        }
        if self.ticks >= 6 && self.cartao.is_none() && self.pergunta_atalho_pendente() && !self.modal_aberto() {
            self.cartao = Some(Cartao::Atalho);
            self.ui.foco = Some(Id::CartaoSim);
            self.layout_sujo = true;
        }
        if self.ticks >= 8 && self.cartao.is_none() && !self.modal_aberto() && !self.copias_respondidas && self.assistente_concluido && !self.pergunta_atalho_pendente() {
            let pendentes = self.copias_antigas_pendentes();
            if !pendentes.is_empty() {
                self.oferecer_limpeza_copias_antigas(false);
            } else {
                self.copias_respondidas = true;
            }
        }
        // Listas e registro.
        if self.ticks % 16 == 0 {
            self.atualizar_listas();
        }
        if self.ticks % 8 == 0 {
            self.atualizar_ram();
        }
        if self.ticks % 4 == 0 {
            self.atualizar_cpu();
        }
        // Oferta de vínculo: uma de cada vez, nunca durante o foco.
        if self.oferta.is_none() && !self.ponte.foco_ativo && self.cartao.is_none() && !self.modal_aberto() && self.ticks > 8 {
            if let Some(oferta) = self.ponte.proxima_oferta() {
                self.oferecer(&oferta);
            }
        }
        // Aviso da válvula que esperou o foco desligar.
        if !self.ponte.foco_ativo && self.cartao.is_none() && !self.modal_aberto() && !self.ponte.pendentes.is_empty() {
            self.mostrar_pendentes_valvula();
        }
        // Atualização esperando pergunta.
        if self.atualizacao_disponivel.is_some() {
            self.oferecer_atualizacao();
        }
        if self.layout_sujo {
            self.despertar();
        }
        if matches!(self.ticks, 1 | 2 | 4 | 6 | 8 | 16 | 32) {
            diagnostico("tick", &format!("{} saida", self.ticks));
        }
        self.em_tick = false;
        if self.sair || self.ponte.saiu {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

struct LinhaPrioridadeTmp {
    nome: String,
    lower: String,
    caminho: String,
    memoria: u64,
    partes: usize,
}

thread_local! {
    static APLICAR_COMBO: std::cell::RefCell<Option<Box<dyn FnOnce(&mut Janela, String)>>> = const { std::cell::RefCell::new(None) };
}

