//! Ações da interface (cada clique/tecla) e o controlador do timer:
//! bandeja, atalho, segunda instância, atualização, assistente, atalho de
//! mesa, cópias antigas, ofertas de vínculo, listas e registro. Nenhuma
//! regra aqui: tudo chama a ponte, com as mesmas confirmações do Python.

use super::dialogos::{abrir, aviso, confirmar_ativacao, confirmar_botoes, confirmar_destrutivo, AcaoBotao, BotaoDlg, Linha, Spec};
use super::dialogos::{dialogo_abrir_arquivo, dialogo_salvar_arquivo, mensagem, mensagem_erro, pedir_nome, pedir_nome_valor};
use super::*;

impl Janela {
    pub(crate) fn ativar(&mut self, id: &Id) {
        // Botão/combo desabilitado não aciona por nenhum caminho
        // (mouse, Enter, Espaço): a ação confere o habilitado.
        if !self.item_habilitado(id) {
            return;
        }
        match id {
            Id::Aba(i) => {
                self.trocar_aba(*i);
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
                let linha_foto = self.foto.as_ref().and_then(|f| f.linhas.iter().find(|l| l.lower == *lower));
                let travado = linha_foto.map(|l| l.travado).unwrap_or(false);
                // Ajudante de aplicativo marcado ("travado") continua
                // clicável: o clique marca ele também. Ignorar o clique
                // prendia a caixinha desmarcada e opaca, sem volta.
                let marcado = linha_foto.map(|l| l.marcado).unwrap_or_else(|| self.ponte.marcados.contains(lower));
                self.ponte.alternar_marcacao(lower, travado || !marcado);
                // Desconhecido marcado durante o foco: caixinha
                // obrigatória agora; sem ela, não fecha.
                if !self.ponte.fechar_manual_pendentes.is_empty() {
                    let confirmacao = crate::ponte::ConfirmacaoAtivacao {
                        desconhecidos: self
                            .ponte
                            .fechar_manual_pendentes
                            .iter()
                            .cloned()
                            .collect(),
                        ..Default::default()
                    };
                    if confirmar_ativacao(self.hwnd, &confirmacao) {
                        self.ponte.confirmar_fechar_manual_pendentes();
                    } else {
                        self.ponte.cancelar_fechar_manual_pendentes();
                    }
                }
                self.atualizar_listas();
            }
            Id::LimparPesquisa => {
                self.definir_texto_campo(CampoId::PesquisaProcessos, "");
            }
            Id::OrdenarProcessos => {
                // Menu suspenso estilo Explorador de Arquivos.
                let opcoes = vec![
                    "Padrão".to_string(),
                    "Nome (A-Z)".to_string(),
                    "Nome (Z-A)".to_string(),
                    "RAM (maior primeiro)".to_string(),
                    "RAM (menor primeiro)".to_string(),
                ];
                self.abrir_combo(Id::OrdenarProcessos, opcoes, |j, escolhido| {
                    j.ui.ordenacao_processos = match escolhido.as_str() {
                        "Nome (A-Z)" => 1,
                        "Nome (Z-A)" => 2,
                        "RAM (maior primeiro)" => 3,
                        "RAM (menor primeiro)" => 4,
                        _ => 0,
                    };
                });
                return;
            }
            Id::LimparPesquisaPrioridade => {
                self.definir_texto_campo(CampoId::PesquisaPrioridade, "");
            }
            Id::OrdenarPrioridade => {
                let opcoes = vec![
                    "Padrão".to_string(),
                    "Nome (A-Z)".to_string(),
                    "Nome (Z-A)".to_string(),
                    "RAM (maior primeiro)".to_string(),
                    "RAM (menor primeiro)".to_string(),
                ];
                self.abrir_combo(Id::OrdenarPrioridade, opcoes, |j, escolhido| {
                    j.ui.ordenacao_prioridade = match escolhido.as_str() {
                        "Nome (A-Z)" => 1,
                        "Nome (Z-A)" => 2,
                        "RAM (maior primeiro)" => 3,
                        "RAM (menor primeiro)" => 4,
                        _ => 0,
                    };
                });
                return;
            }
            Id::ConexaoFoco => {
                let opcoes = self.ponte.nomes_perfis();
                self.abrir_combo(Id::ConexaoFoco, opcoes, |j, escolhido| {
                    j.ui.conexao_foco = escolhido;
                });
                return;
            }
            Id::ConexaoCpu => {
                let mut opcoes = vec!["Não ligar".to_string()];
                opcoes.extend(self.ponte.nomes_ajustes("cpu"));
                self.abrir_combo(Id::ConexaoCpu, opcoes, |j, escolhido| {
                    j.ui.conexao_cpu = escolhido;
                });
                return;
            }
            Id::ConexaoConfiguracao => {
                let mut opcoes = vec!["Não ligar".to_string()];
                opcoes.extend(self.ponte.nomes_ajustes("configuracao"));
                self.abrir_combo(Id::ConexaoConfiguracao, opcoes, |j, escolhido| {
                    j.ui.conexao_configuracao = escolhido;
                });
                return;
            }
            Id::ConexaoPrioridade => {
                let mut opcoes = vec!["Não ligar".to_string()];
                opcoes.extend(self.ponte.nomes_prioridade());
                self.abrir_combo(Id::ConexaoPrioridade, opcoes, |j, escolhido| {
                    j.ui.conexao_prioridade = escolhido;
                });
                return;
            }
            Id::CriarConexao => {
                let foco = if self.ponte.nomes_perfis().iter().any(|n| *n == self.ui.conexao_foco) {
                    self.ui.conexao_foco.clone()
                } else {
                    self.ponte.perfil_atual.clone()
                };
                // Sobrescrever ligação existente só confirmando.
                let mut conflitos: Vec<String> = Vec::new();
                if self.ui.conexao_cpu != "Não ligar" {
                    if let Some(atual) = self.ponte.ligado_ao_foco("cpu", &foco) {
                        if atual != self.ui.conexao_cpu {
                            conflitos.push(format!("a ligação de CPU \"{atual}\" sai e entra \"{}\"", self.ui.conexao_cpu));
                        }
                    }
                }
                if self.ui.conexao_configuracao != "Não ligar" {
                    if let Some(atual) = self.ponte.ligado_ao_foco("configuracao", &foco) {
                        if atual != self.ui.conexao_configuracao {
                            conflitos.push(format!("a ligação de configuração \"{atual}\" sai e entra \"{}\"", self.ui.conexao_configuracao));
                        }
                    }
                }
                if !conflitos.is_empty()
                    && !confirmar_botoes(
                        self.hwnd,
                        "Trocar ligação",
                        &format!(
                            "No perfil \"{foco}\", {}. Trocar a ligação?",
                            conflitos.join("; ")
                        ),
                        "Trocar ligação",
                        "Cancelar",
                    )
                {
                    self.despertar();
                    return;
                }
                let mut ligou = false;
                let mut erro: Option<String> = None;
                if self.ui.conexao_cpu != "Não ligar" {
                    let nome = self.ui.conexao_cpu.clone();
                    match self.ponte.ligar_ao_foco("cpu", &foco, Some(&nome)) {
                        Ok(()) => ligou = true,
                        Err(e) => erro = Some(e),
                    }
                }
                if erro.is_none() && self.ui.conexao_configuracao != "Não ligar" {
                    let nome = self.ui.conexao_configuracao.clone();
                    match self.ponte.ligar_ao_foco("configuracao", &foco, Some(&nome)) {
                        Ok(()) => ligou = true,
                        Err(e) => erro = Some(e),
                    }
                }
                if erro.is_none() && self.ui.conexao_prioridade != "Não ligar" {
                    let nome = self.ui.conexao_prioridade.clone();
                    match self.ponte.ligar_prioridade_ao_foco(&foco, &nome, true) {
                        Ok(()) => ligou = true,
                        Err(e) => erro = Some(e),
                    }
                }
                if let Some(erro) = erro {
                    mensagem(self.hwnd, "Criar ligação", &erro);
                    self.despertar();
                    return;
                }
                if ligou {
                    self.ponte.registrar(&format!(
                        "Ligação criada para o perfil \"{foco}\"."
                    ));
                } else {
                    mensagem(self.hwnd, "Criar ligação", "Escolha pelo menos um perfil para ligar. \"Não ligar\" não cria ligação.");
                    self.despertar();
                    return;
                }
            }
            Id::DesfazerConexao(tipo, foco, alvo) => {
                let (tipo, foco, alvo) = (tipo.clone(), foco.clone(), alvo.clone());
                let resultado = if tipo == "prioridade" {
                    self.ponte.ligar_prioridade_ao_foco(&foco, &alvo, false)
                } else {
                    self.ponte.ligar_ao_foco(&tipo, &foco, None)
                };
                if let Err(erro) = resultado {
                    mensagem(self.hwnd, "Desfazer ligação", &erro);
                    self.despertar();
                    return;
                }
                let rotulo_tipo = match tipo.as_str() {
                    "cpu" => "perfil de CPU",
                    "configuracao" => "perfil de configuração",
                    _ => "perfil de prioridade",
                };
                self.ponte.registrar(&format!(
                    "Ligação desfeita: {rotulo_tipo} \"{alvo}\" saiu do perfil \"{foco}\"."
                ));
            }
            Id::RegistroAtivacaoConfig => {
                self.mostrar_configuracoes_ativacao();
                return;
            }
            Id::PerfilLinha(tipo, nome) => {
                let (tipo, nome) = (tipo.clone(), nome.clone());
                self.alternar_selecao_perfil(&tipo, &nome);
            }
            Id::GrupoSeta(pasta) => {
                if !self.ui.grupos_recolhidos.remove(pasta) {
                    self.ui.grupos_recolhidos.insert(pasta.clone());
                }
            }
            Id::GrupoCabecalho(pasta) => {
                // Marcar o nome do grupo seleciona o grupo inteiro.
                let membros = self
                    .ponte
                    .grupos_perfis()
                    .into_iter()
                    .find(|(p, _)| p == pasta)
                    .map(|(_, m)| m)
                    .unwrap_or_default();
                let todos = !membros.is_empty()
                    && membros.iter().all(|m| {
                        self.ui
                            .perfis_selecionados
                            .contains(&("foco".to_string(), m.clone()))
                    });
                for membro in membros {
                    let chave = ("foco".to_string(), membro);
                    if todos {
                        self.ui.perfis_selecionados.remove(&chave);
                    } else {
                        self.ui.perfis_selecionados.insert(chave);
                    }
                }
            }
            Id::ExportarSelecionados => {
                self.exportar_selecionados();
                return;
            }
            Id::BackupPerfis => {
                self.backup_perfis();
                return;
            }
            Id::ImportarPerfis => {
                self.importar_perfis();
                return;
            }
            Id::AgruparDesagrupar => {
                self.agrupar_desagrupar();
                return;
            }
            Id::NovoPerfilCpu => {
                self.novo_perfil_ajustes("cpu");
                return;
            }
            Id::NovoPerfilConfiguracao => {
                self.novo_perfil_ajustes("configuracao");
                return;
            }
            Id::DetalhesVoltar => {
                self.ui.detalhes_perfil = None;
            }
            Id::DetalheCpuLigada => {
                self.escolher_ligado("cpu");
                return;
            }
            Id::DetalheConfigLigada => {
                self.escolher_ligado("configuracao");
                return;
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
                // Redundante declarado: marcação já salva sozinha
                // na hora; o botão saiu da tela.
                self.ponte.salvar_perfil_atual();
            }
            Id::NovoPerfil => {
                if let Some(nome) = pedir_nome(self.hwnd, "Novo perfil", "Nome do perfil:", true) {
                    if let Err(erro) = self.ponte.novo_perfil(&nome) {
                        mensagem(self.hwnd, "Novo perfil", &erro);
                    }
                    self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                    self.atualizar_listas();
                }
                self.despertar();
                return;
            }
            Id::DuplicarPerfil => {
                self.ponte.duplicar_perfil_atual();
                self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                self.atualizar_listas();
            }
            Id::ExcluirPerfil => {
                if self.ponte.nomes_perfis().len() <= 1 {
                    mensagem(self.hwnd, "Excluir perfil", "É o único perfil. Crie outro perfil antes de excluir este.");
                } else if confirmar_destrutivo(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir \"{}\"? Não volta.", nome_exibicao(&self.ponte.perfil_atual, NOME_PERFIL_LIMITE_MENSAGEM)),
                    "Excluir perfil",
                ) {
                    if let Err(erro) = self.ponte.excluir_perfil_atual() {
                        mensagem(self.hwnd, "Excluir perfil", &erro);
                    }
                    self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                    self.atualizar_listas();
                }
                self.despertar();
                return;
            }
            Id::SugestaoVinculo(nome) => {
                let nome = nome.clone();
                self.definir_texto_campo(CampoId::VinculoNome, &nome);
                self.despertar();
            }
            Id::Vincular => {
                // Nome completo do perfil (sem truncar): perfil com
                // nome longo vincula igual.
                let texto = super::campo::ler_texto(self.edits[&CampoId::VinculoNome]);
                let perfil = if self.ponte.nomes_perfis().iter().any(|n| *n == self.ui.vinculo_perfil) {
                    self.ui.vinculo_perfil.clone()
                } else {
                    self.ponte.perfil_atual.clone()
                };
                if texto.trim().is_empty() {
                    mensagem(self.hwnd, "Vincular aplicativo", "Escreva o nome do aplicativo (ex.: bf4.exe) e escolha o perfil.");
                } else {
                    match self.ponte.vincular(&texto, &perfil, false) {
                        Ok(_) => {}
                        Err(erro) if erro.contains("já está vinculado") => {
                            if confirmar_botoes(
                                self.hwnd,
                                "Trocar vínculo",
                                &format!("{erro} Trocar para \"{perfil}\"?"),
                                "Trocar vínculo",
                                "Cancelar",
                            ) {
                                if let Err(erro) = self.ponte.vincular(&texto, &perfil, true) {
                                    mensagem(self.hwnd, "Trocar vínculo", &erro);
                                }
                            }
                        }
                        Err(erro) => mensagem(self.hwnd, "Vincular aplicativo", &erro),
                    }
                }
            }
            Id::RemoverVinculo => {
                let nome = nome_vinculo_digitado(&super::campo::ler_texto(self.edits[&CampoId::VinculoNome]));
                if !self.ponte.vinculos.contains_key(&nome) {
                    mensagem(self.hwnd, "Remover vínculo deste aplicativo", "Escreva o nome de um aplicativo vinculado para remover o vínculo dele.");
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
                // Redundante declarado: marcação/nível já salvam
                // sozinhos na hora; o botão saiu da tela.
                self.salvar_prioridade_automatico();
            }
            Id::NovaPrioridade => {
                if let Some(nome) = pedir_nome(self.hwnd, "Novo perfil de prioridade", "Nome do perfil:", true) {
                    if let Err(erro) = self.ponte.novo_perfil_prioridade(&nome) {
                        mensagem(self.hwnd, "Novo perfil de prioridade", &erro);
                    }
                    self.reiniciar_marcao_prioridade();
                }
                self.despertar();
                return;
            }
            Id::ExcluirPrioridade => {
                if self.ponte.nomes_prioridade().len() <= 1 {
                    mensagem(self.hwnd, "Excluir perfil", "É o único perfil de prioridade. Crie outro antes de excluir este.");
                } else if confirmar_destrutivo(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir \"{}\"? Não volta.", nome_exibicao(&self.ponte.prioridade_selecionada(), NOME_PERFIL_LIMITE_MENSAGEM)),
                    "Excluir perfil",
                ) {
                    if let Err(erro) = self.ponte.excluir_prioridade_selecionada() {
                        mensagem(self.hwnd, "Excluir perfil", &erro);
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
                    mensagem(self.hwnd, "Aplicar agora aos marcados", "Selecione pelo menos um aplicativo.");
                } else {
                    if escolhidos.values().any(|n| n == "Tempo real")
                        && !confirmar_botoes(self.hwnd, "Aplicar agora aos marcados", "Tempo real pode travar o PC inteiro. Aplicar mesmo assim?", "Aplicar mesmo assim", "Cancelar")
                    {
                        self.despertar();
                        return;
                    }
                    let (aplicados, recusados) = self.ponte.aplicar_prioridade_agora(&escolhidos);
                    mensagem(
                        self.hwnd,
                        "Aplicar agora aos marcados",
                        &format!(
                            "Prioridade aplicada em {}.{}",
                            crate::ponte::plural(aplicados, "parte", "partes"),
                            if recusados > 0 {
                                format!(
                                    "\n{} pelo Windows.",
                                    crate::ponte::plural(recusados, "parte recusada", "partes recusadas")
                                )
                            } else {
                                String::new()
                            }
                        ),
                    );
                }
                self.despertar();
                return;
            }
            Id::PrioCaixa(lower) => {
                let atual = self.ui.prioridade_marcados.get(lower).copied().unwrap_or(false);
                self.ui.prioridade_marcados.insert(lower.clone(), !atual);
                self.salvar_prioridade_automatico();
            }
            Id::PrioNivel(lower) => {
                let lower = lower.clone();
                let niveis: Vec<String> = PRIORITY_LEVELS.iter().map(|(n, _)| n.to_string()).collect();
                self.abrir_combo(Id::PrioNivel(lower.clone()), niveis, move |j, escolhido| {
                    j.ui.prioridade_niveis.insert(lower.clone(), escolhido);
                    // Nível escolhido marca e salva na hora.
                    j.ui.prioridade_marcados.insert(lower, true);
                    j.salvar_prioridade_automatico();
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
            Id::CfgReabrir => self.alternar_config_bool("reabrir_fechadas", false),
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
        // Lista liberada (aba Prioridade fechada, etapa 19): só
        // limpa o estado derivado; ao voltar, a lista reconstruída
        // repõe marcação e nível do perfil salvo (salvar é
        // automático, nada se perde).
        if self.prioridade.is_empty() {
            self.ui.prioridade_marcados.clear();
            self.ui.prioridade_niveis.clear();
            self.assinatura_prioridade.clear();
            self.assinatura_prioridade.shrink_to_fit();
            return;
        }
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
        super::combo::abrir(self.hwnd, super::combo::AlvoCombo::Item(id.clone()), opcoes, selecionado, rect_tela, escala, fonte);
        // Depois de abrir: fechar um popup anterior avisa o dono
        // na hora e limparia este estado se fosse antes.
        self.ui.combo_aberto = if super::combo::aberto() {
            Some(id)
        } else {
            APLICAR_COMBO.with(|a| *a.borrow_mut() = None);
            None
        };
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

    /// O popup devolveu a escolha (índice >= 0) ou fechou sem
    /// escolher (-1: Esc/clique fora, só limpa o estado).
    pub(crate) fn combo_escolheu(&mut self, indice: isize) {
        self.ui.combo_aberto = None;
        if indice < 0 {
            APLICAR_COMBO.with(|a| *a.borrow_mut() = None);
            let _ = super::combo::ultima_escolha();
            self.despertar();
            return;
        }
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

    /// Salvar automático da Prioridade: grava marcações/níveis
    /// no perfil selecionado, mesmo nome, a cada modificação.
    pub(crate) fn salvar_prioridade_automatico(&mut self) {
        let marcados: BTreeMap<String, String> = self
            .ui
            .prioridade_marcados
            .iter()
            .filter(|(_, m)| **m)
            .filter_map(|(l, _)| self.ui.prioridade_niveis.get(l).map(|n| (l.clone(), n.clone())))
            .collect();
        let visiveis: BTreeSet<String> =
            self.prioridade.iter().map(|l| l.lower.clone()).collect();
        self.ponte.salvar_prioridade(&marcados, &visiveis);
    }

    /// Botão, bandeja e Ctrl+Alt+F: confirma o que vai fechar e ativa.
    pub(crate) fn alternar_foco(&mut self) {
        // Trava de reentrada de todos os caminhos: botão, bandeja,
        // Ctrl+Alt+F e oferta passam por aqui.
        if self.ativando || self.ponte.transicao_foco {
            return;
        }
        if self.ponte.foco_ativo {
            match self.ponte.desativar_foco() {
                Ok(()) => self.mostrar_pendentes_valvula(),
                Err(erro) => mensagem(self.hwnd, "Desativar foco", &erro),
            }
            self.sincronizar_bandeira();
            self.layout_sujo = true;
            self.despertar();
            return;
        }
        match self.ponte.o_que_vai_fechar_grupos() {
            Ok(grupos) => {
                // Conjunto confirmado exato: só estes executáveis
                // fecham; quem abrir durante o diálogo fica.
                let confirmados: BTreeSet<String> =
                    grupos.iter().map(|item| item.lower.clone()).collect();
                if !grupos.is_empty() {
                    // Uma confirmação só, com as seções que houver:
                    // aviso forte e desconhecido marcado, cada um
                    // com a sua caixinha obrigatória.
                    let confirmacao = crate::ponte::ConfirmacaoAtivacao::montar(&grupos);
                    if !confirmar_ativacao(self.hwnd, &confirmacao) {
                        self.despertar();
                        return;
                    }
                }
                match self.ponte.preparar_ativacao(&confirmados) {
                    Ok(plano) => {
                        self.ativando = true;
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.ativacao_rx = Some(rx);
                        std::thread::spawn(move || {
                            let fechados = plano.executar_fechamento();
                            let _ = tx.send((plano, fechados));
                        });
                    }
                    Err(erro) => mensagem(self.hwnd, "Ativar foco", &erro),
                }
            }
            Err(erro) => mensagem(self.hwnd, "Ativar foco", &erro),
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
        if modo_foco_win::puro_ui::pode_esconder_para_bandeja(
            fechar_ocultos,
            self.bandeja.is_some(),
        ) {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        } else {
            // Sem bandeja viva, esconder nao tem volta: avisa e
            // fecha de verdade.
            if fechar_ocultos && self.bandeja.is_none() {
                self.avisar_sem_bandeja();
            }
            self.sair_de_verdade();
        }
    }

    pub(crate) fn sair_de_verdade(&mut self) {
        if self.ativando || self.ponte.transicao_foco {
            mensagem(self.hwnd, "Sair do Modo Foco", "Estou ativando ou desativando o foco. Espere terminar para sair; nada foi fechado.");
            self.despertar();
            return;
        }
        if self.ponte.foco_ativo
            && !confirmar_botoes(
                self.hwnd,
                "Sair do Modo Foco",
                "O foco está ativo. Desativar o foco, voltar tudo e sair?",
                "Desativar e sair",
                "Cancelar",
            )
        {
            return;
        }
        // Restaurar síncrono e conferido antes de destruir a janela.
        match self.ponte.encerrar() {
            Ok(()) => {
                self.sair = true;
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
            Err(erro) => {
                mensagem(self.hwnd, "Sair do Modo Foco", &erro);
                self.sincronizar_bandeira();
                self.despertar();
            }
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
                        mensagem(self.hwnd, "Criar atalho", "Não consegui criar o atalho na Área de Trabalho. Nada mudou; tente de novo.");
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
                    "Cópias antigas",
                    "O foco está ativo. Desative o foco e tente de novo; nada foi mexido.",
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
                    "Cópias antigas",
                    "Não há cópias antigas para mandar para a Lixeira.",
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
                titulo: "Cópias antigas".to_string(),
                linhas: vec![
                    Linha::Titulo("Mandar cópias antigas para a Lixeira?".to_string()),
                    Linha::Paragrafo(format!(
                        "Cópias antigas que não são mais usadas: {amigaveis}. \
                         Mandar para a Lixeira? Dá para recuperar de lá."
                    )),
                    Linha::Nota("Se manter, não pergunto de novo. Dá para mandar depois em Configurações.".to_string()),
                ],
                botoes: vec![
                    BotaoDlg::novo("Mandar para a Lixeira", EstiloBotao::Primario),
                    BotaoDlg::novo("Manter por enquanto", EstiloBotao::Secundario),
                ],
                padrao: 0,
                cancelar: Some(1),
                largura: 440,
                titulo_vermelho: false,
                sincronizar_oferta: false,
                ligadas: Vec::new(),
                exigir_marcado: false,
                caixas_obrigatorias: Vec::new(),
                acoes: Vec::new(),
            },
        );
        if resultado.map(|r| r.botao == 0).unwrap_or(false) {
            if !self.ponte.excluir_copias_antigas() {
                aviso(self.hwnd, "Cópias antigas", "Não consegui mandar as cópias antigas para a Lixeira. Nada foi apagado; tente de novo.");
            } else {
                mensagem(
                    self.hwnd,
                    "Cópias antigas",
                    "Cópias antigas na Lixeira. Se mudar de ideia, dá para recuperar de lá.",
                );
            }
        } else {
            self.ponte.manter_copias_antigas();
        }
        self.despertar();
    }

    // ---- limpar e desinstalar ----------------------------------------

    fn texto_plano(plano: &[std::path::PathBuf]) -> String {
        let mut linhas: Vec<String> = plano
            .iter()
            .take(25)
            .map(|p| format!("- {}", p.display()))
            .collect();
        if plano.len() > 25 {
            linhas.push(format!("... e mais {} ({} no total)", plano.len() - 25, plano.len()));
        }
        if linhas.is_empty() {
            "Nenhum arquivo para mandar para a Lixeira.".to_string()
        } else {
            linhas.join("\n")
        }
    }

    fn limpar_dados(&mut self) {
        if self.ponte.foco_ativo || self.ativando || self.ponte.transicao_foco {
            mensagem(self.hwnd, "Limpar perfis e configurações", "O foco está ativo ou mudando. Desative o foco e tente de novo; nada foi apagado.");
            self.despertar();
            return;
        }
        // Lista confirmada é a lista executada.
        let plano = self.ponte.plano_limpar();
        if !confirmar_destrutivo(
            self.hwnd,
            "Limpar perfis e configurações",
            &format!(
                "Mandar para a Lixeira e limpar? Estes arquivos saem:\n\n{}\n\nO Modo Foco continua instalado e abre como novo. Dá para recuperar da Lixeira.",
                Self::texto_plano(&plano)),
            "Mandar para a Lixeira e limpar",
        ) {
            self.despertar();
            return;
        }
        match self.ponte.limpar_dados(&plano) {
            Err(erro) => aviso(self.hwnd, "Limpar perfis e configurações", &erro),
            Ok(()) => {
                mensagem(
                    self.hwnd,
                    "Limpar perfis e configurações",
                    "Perfis e configurações na Lixeira. Vou fechar; ao abrir, o Modo Foco abre como novo.",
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
        if self.ponte.foco_ativo || self.ativando || self.ponte.transicao_foco {
            mensagem(self.hwnd, "Desinstalar o Modo Foco", "O foco está ativo ou mudando. Desative o foco e tente de novo; nada foi apagado.");
            self.despertar();
            return;
        }
        let plano = self.ponte.plano_desinstalar();
        if !confirmar_destrutivo(
            self.hwnd,
            "Desinstalar o Modo Foco",
            &format!(
                "Mandar para a Lixeira e desinstalar? Estes arquivos e atalhos saem:\n\n{}\n\nO Modo Foco fecha e sai junto. Dá para recuperar da Lixeira. Para só começar do zero, cancele e use Limpar perfis e configurações.",
                Self::texto_plano(&plano)),
            "Mandar para a Lixeira e desinstalar",
        ) {
            self.despertar();
            return;
        }
        match self.ponte.desinstalar(&plano) {
            Err(erro) => aviso(self.hwnd, "Desinstalar o Modo Foco", &erro),
            Ok(()) => {
                mensagem(
                    self.hwnd,
                    "Desinstalar o Modo Foco",
                    "Vou fechar o Modo Foco; ele, os perfis e os atalhos vão para a Lixeira e dá para recuperar de lá.",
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


    /// Marcar/desmarcar na aba Perfis. Perfil de foco ligado a CPU ou
    /// configuração marca o ligado junto (e desmarcar solta junto).
    fn alternar_selecao_perfil(&mut self, tipo: &str, nome: &str) {
        let chave = (tipo.to_string(), nome.to_string());
        let marcar = !self.ui.perfis_selecionados.contains(&chave);
        if marcar {
            self.ui.perfis_selecionados.insert(chave);
        } else {
            self.ui.perfis_selecionados.remove(&chave);
        }
        if tipo == "foco" {
            for t in ["cpu", "configuracao"] {
                if let Some(ligado) = self.ponte.ligado_ao_foco(t, nome) {
                    let chave = (t.to_string(), ligado);
                    if marcar {
                        self.ui.perfis_selecionados.insert(chave);
                    } else {
                        self.ui.perfis_selecionados.remove(&chave);
                    }
                }
            }
        }
    }

    fn rotulo_tipo_perfil(tipo: &str) -> &'static str {
        match tipo {
            "foco" => "perfil de foco",
            "cpu" => "perfil de CPU",
            "configuracao" => "perfil de configuração",
            _ => "perfil de prioridade",
        }
    }

    /// Botão direito num perfil (ou numa pasta): menu no lugar do clique.
    pub(crate) fn mouse_direito(&mut self, x: i32, y: i32) {
        let Some((id, _)) = self.item_em(x, y) else {
            return;
        };
        match id {
            Id::PerfilLinha(tipo, nome) => {
                let marcado = self
                    .ui
                    .perfis_selecionados
                    .contains(&(tipo.clone(), nome.clone()));
                let opcoes = vec![
                    if marcado { "Tirar da seleção".to_string() } else { "Selecionar para exportar/agrupar".to_string() },
                    "Detalhes".to_string(),
                    "Duplicar".to_string(),
                    "Renomear".to_string(),
                    "Exportar este perfil".to_string(),
                    "Excluir perfil".to_string(),
                ];
                self.abrir_menu_ponto(x, y, opcoes, move |j, escolhido| {
                    j.acao_menu_perfil(&tipo, &nome, &escolhido);
                });
            }
            Id::GrupoCabecalho(pasta) => {
                let opcoes = vec![
                    "Selecionar pasta inteira".to_string(),
                    "Tirar pasta da seleção".to_string(),
                    "Renomear pasta".to_string(),
                    "Desagrupar pasta (os perfis ficam)".to_string(),
                ];
                self.abrir_menu_ponto(x, y, opcoes, move |j, escolhido| {
                    let membros = j
                        .ponte
                        .grupos_perfis()
                        .into_iter()
                        .find(|(p, _)| *p == pasta)
                        .map(|(_, m)| m)
                        .unwrap_or_default();
                    match escolhido.as_str() {
                        "Selecionar pasta inteira" => {
                            for m in membros {
                                j.ui.perfis_selecionados.insert(("foco".to_string(), m));
                            }
                        }
                        "Tirar pasta da seleção" => {
                            for m in membros {
                                j.ui.perfis_selecionados.remove(&("foco".to_string(), m));
                            }
                        }
                        "Renomear pasta" => {
                            if let Some(novo) = pedir_nome_valor(
                                j.hwnd,
                                "Renomear pasta",
                                "Nome da pasta:",
                                &pasta,
                                "Renomear",
                                true,
                            ) {
                                if let Err(erro) = j.ponte.renomear_grupo(&pasta, &novo) {
                                    mensagem(j.hwnd, "Renomear pasta", &erro);
                                }
                            }
                        }
                        "Desagrupar pasta (os perfis ficam)" => {
                            j.ponte.desagrupar_perfis(&membros);
                            j.ui.agrupado = false;
                        }
                        _ => {}
                    }
                    j.despertar();
                });
            }
            _ => {}
        }
    }

    fn acao_menu_perfil(&mut self, tipo: &str, nome: &str, escolhido: &str) {
        match escolhido {
            "Selecionar para exportar/agrupar" | "Tirar da seleção" => self.alternar_selecao_perfil(tipo, nome),
            "Detalhes" => {
                self.ui.detalhes_perfil = Some((tipo.to_string(), nome.to_string()));
            }
            "Duplicar" => match self.ponte.duplicar_perfil(tipo, nome) {
                Ok(novo) => mensagem(
                    self.hwnd,
                    "Duplicar perfil",
                    &format!("Perfil duplicado como \"{novo}\"."),
                ),
                Err(erro) => mensagem(self.hwnd, "Duplicar perfil", &erro),
            },
            "Renomear" => {
                if let Some(novo) = pedir_nome_valor(
                    self.hwnd,
                    "Renomear perfil",
                    "Nome do perfil:",
                    nome,
                    "Renomear",
                    true,
                ) {
                    match self.ponte.renomear_perfil(tipo, nome, &novo) {
                        Ok(()) => {
                            // Seleção e detalhes acompanham o nome novo.
                            if self
                                .ui
                                .perfis_selecionados
                                .remove(&(tipo.to_string(), nome.to_string()))
                            {
                                self.ui
                                    .perfis_selecionados
                                    .insert((tipo.to_string(), novo.trim().to_string()));
                            }
                            if self.ui.detalhes_perfil
                                == Some((tipo.to_string(), nome.to_string()))
                            {
                                self.ui.detalhes_perfil =
                                    Some((tipo.to_string(), novo.trim().to_string()));
                            }
                            self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                            self.atualizar_listas();
                        }
                        Err(erro) => mensagem(self.hwnd, "Renomear perfil", &erro),
                    }
                }
            }
            "Excluir perfil" => {
                if confirmar_destrutivo(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir o {} \"{nome}\"? Não volta. As ligações dele saem junto.", Self::rotulo_tipo_perfil(tipo)),
                    "Excluir perfil",
                ) {
                    let resultado = match tipo {
                        "foco" => self.ponte.excluir_perfil(nome),
                        "prioridade" => self.ponte.excluir_prioridade(nome),
                        "cpu" | "configuracao" => self.ponte.excluir_ajustes(tipo, nome),
                        _ => Err("Não reconheci esse tipo de perfil. Nada foi excluído.".into()),
                    };
                    match resultado {
                        Ok(()) => {
                            self.ui.perfis_selecionados
                                .remove(&(tipo.to_string(), nome.to_string()));
                            if self.ui.detalhes_perfil
                                == Some((tipo.to_string(), nome.to_string()))
                            {
                                self.ui.detalhes_perfil = None;
                            }
                            self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                            self.reiniciar_marcao_prioridade();
                            self.atualizar_listas();
                        }
                        Err(erro) => mensagem(self.hwnd, "Excluir perfil", &erro),
                    }
                }
            }
            "Exportar este perfil" => {
                self.exportar_marcados(
                    &[(tipo.to_string(), nome.to_string())],
                    "modo-foco-perfis.json",
                    false,
                );
                return;
            }
            _ => {}
        }
        self.despertar();
    }

    /// Menu suspenso no ponto do clique (botão direito).
    fn abrir_menu_ponto(
        &mut self,
        x: i32,
        y: i32,
        opcoes: Vec<String>,
        ao_escolher: impl FnOnce(&mut Janela, String) + 'static,
    ) {
        APLICAR_COMBO.with(|a| *a.borrow_mut() = Some(Box::new(ao_escolher)));
        let mut origem = POINT { x, y };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(self.hwnd, &mut origem);
        }
        let rect_tela = RECT {
            left: origem.x,
            top: origem.y,
            right: origem.x + 1,
            bottom: origem.y + 1,
        };
        let escala = self.escala;
        let fonte = self
            .tela
            .as_ref()
            .map(|t| t.fontes.pegar(Fonte::Dez))
            .unwrap_or_default();
        super::combo::abrir(
            self.hwnd,
            super::combo::AlvoCombo::Item(Id::Nenhum),
            opcoes,
            0,
            rect_tela,
            escala,
            fonte,
        );
        self.ui.combo_aberto = if super::combo::aberto() {
            Some(Id::Nenhum)
        } else {
            APLICAR_COMBO.with(|a| *a.borrow_mut() = None);
            None
        };
    }

    fn exportar_selecionados(&mut self) {
        let marcados: Vec<(String, String)> =
            self.ui.perfis_selecionados.iter().cloned().collect();
        if marcados.is_empty() {
            mensagem(
                self.hwnd,
                "Exportar perfis",
                "Selecione pelo menos um perfil para exportar.",
            );
            self.despertar();
            return;
        }
        self.exportar_marcados(&marcados, "modo-foco-perfis.json", false);
    }

    fn backup_perfis(&mut self) {
        // Backup de tudo: perfis + geral (configurações,
        // vínculos, seleções, catálogo e última ativação).
        let marcados: Vec<(String, String)> = self
            .ponte
            .exportacoes_backup()
            .into_iter()
            .map(|(tipo, nome, _)| (tipo, nome))
            .collect();
        self.exportar_marcados(&marcados, "modo-foco-backup-perfis.json", true);
    }

    /// Exporta os marcados num arquivo único, no caminho escolhido.
    fn exportar_marcados(&mut self, marcados: &[(String, String)], nome_sugerido: &str, backup: bool) {
        let Some(caminho) = dialogo_salvar_arquivo(self.hwnd, "Exportar perfis", nome_sugerido)
        else {
            self.despertar();
            return;
        };
        match self.ponte.exportar_para_arquivo(marcados, &caminho, backup) {
            Ok(gravados) => mensagem(
                self.hwnd,
                "Exportar perfis",
                &format!(
                    "{} num arquivo só.\nÉ só mandar o arquivo para quem quiser usar.",
                    crate::ponte::plural(gravados, "perfil exportado", "perfis exportados")
                ),
            ),
            Err(erro) => mensagem_erro(self.hwnd, "Exportar perfis", &erro),
        }
        self.despertar();
    }

    /// Botão único Agrupado/Desagrupado: agrupa os perfis de foco
    /// marcados numa pasta; clicando de novo, solta os marcados.
    fn agrupar_desagrupar(&mut self) {
        let marcados: Vec<String> = self
            .ui
            .perfis_selecionados
            .iter()
            .filter(|(tipo, _)| tipo == "foco")
            .map(|(_, nome)| nome.clone())
            .collect();
        if marcados.is_empty() {
            mensagem(
                self.hwnd,
                "Agrupar marcados em pasta",
                "Selecione os perfis de foco que vão entrar na pasta.",
            );
            self.despertar();
            return;
        }
        if self.ui.agrupado {
            self.ponte.desagrupar_perfis(&marcados);
            self.ui.agrupado = false;
        } else {
            let Some(pasta) = pedir_nome_valor(
                self.hwnd,
                "Agrupar marcados em pasta",
                "Nome da pasta:",
                "",
                "Agrupar marcados",
                true,
            ) else {
                self.despertar();
                return;
            };
            match self.ponte.agrupar_perfis(&pasta, &marcados) {
                Ok(()) => self.ui.agrupado = true,
                Err(erro) => mensagem(self.hwnd, "Agrupar marcados em pasta", &erro),
            }
        }
        self.despertar();
    }

    fn novo_perfil_ajustes(&mut self, tipo: &str) {
        let (titulo, rotulo) = if tipo == "cpu" {
            ("Novo perfil de CPU", "Nome do perfil de CPU:")
        } else {
            ("Novo perfil de configuração", "Nome do perfil de configuração:")
        };
        if let Some(nome) = pedir_nome(self.hwnd, titulo, rotulo, true) {
            match self.ponte.criar_perfil_ajustes(tipo, &nome) {
                Ok(_) => {}
                Err(erro) => mensagem(self.hwnd, titulo, &erro),
            }
        }
        self.despertar();
    }

    /// Nos Detalhes do perfil de foco: escolher CPU/configuração ligada.
    fn escolher_ligado(&mut self, tipo: &str) {
        let Some((_, perfil_foco)) = self.ui.detalhes_perfil.clone() else {
            return;
        };
        let mut opcoes = vec!["Não ligar".to_string()];
        opcoes.extend(self.ponte.nomes_ajustes(tipo));
        let id = if tipo == "cpu" {
            Id::DetalheCpuLigada
        } else {
            Id::DetalheConfigLigada
        };
        let tipo = tipo.to_string();
        self.abrir_combo(id, opcoes, move |j, escolhido| {
            let nome = (escolhido != "Não ligar").then_some(escolhido.as_str());
            if let Err(erro) = j.ponte.ligar_ao_foco(&tipo, &perfil_foco, nome) {
                mensagem(j.hwnd, "Ligar a este perfil", &erro);
            }
        });
    }

    /// Configurações que estavam ativas na última ativação.
    fn mostrar_configuracoes_ativacao(&mut self) {
        let Some(ultima) = self.ponte.ultima_ativacao.clone() else {
            mensagem(self.hwnd, "Registro da ativação", "Nenhuma ativação registrada ainda. Ative o foco uma vez e o registro aparece aqui.");
            self.despertar();
            return;
        };
        let quando = ultima.get("quando").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let perfil = ultima.get("perfil").and_then(|v| v.as_str()).unwrap_or("");
        let foto = ultima.get("configuracoes").cloned();
        let mut linhas = vec![Linha::Paragrafo(format!(
            "Registro da ativação: {} · perfil \"{perfil}\".",
            crate::ponte::data_hora_local(quando)
        ))];
        match foto {
            Some(foto) if foto.as_object().map(|o| !o.is_empty()).unwrap_or(false) => {
                let mut textos = crate::ponte::linhas_ajustes_cpu(&foto);
                textos.extend(crate::ponte::linhas_ajustes_configuracao(&foto));
                linhas.push(Linha::Lista(textos));
            }
            _ => linhas.push(Linha::Paragrafo(
                "Não guardei as configurações desta ativação. Da próxima ativação em diante, elas ficam aqui."
                    .to_string(),
            )),
        }
        let _ = abrir(
            self.hwnd,
            Spec {
                titulo: "Configurações da ativação".to_string(),
                linhas,
                botoes: vec![BotaoDlg::novo("Fechar", EstiloBotao::Primario)],
                padrao: 0,
                cancelar: Some(0),
                largura: 520,
                titulo_vermelho: false,
                sincronizar_oferta: false,
                ligadas: Vec::new(),
                exigir_marcado: false,
                caixas_obrigatorias: Vec::new(),
                acoes: vec![AcaoBotao::Fechar],
            },
        );
        self.despertar();
    }

    /// Importar com prévia: nome repetido entra como "(1)", sem
    /// sobrescrever nada em silêncio.
    fn importar_perfis(&mut self) {
        if self.ponte.foco_ativo || self.ativando || self.ponte.transicao_foco {
            mensagem(self.hwnd, "Importar perfis", "Desative o foco para importar perfis. Nada foi importado.");
            self.despertar();
            return;
        }
        let Some(caminho) = dialogo_abrir_arquivo(self.hwnd) else {
            self.despertar();
            return;
        };
        let previa_core = match self.ponte.validar_importacao_arquivo(&caminho) {
            Ok(e) => e,
            Err(erro) => {
                let texto = if erro.contains("Nada foi importado") {
                    erro
                } else {
                    format!("{erro} Nada foi importado.")
                };
                mensagem_erro(self.hwnd, "Importar perfis", &texto);
                self.despertar();
                return;
            }
        };
        let exportacoes = &previa_core.exportacoes;
        // Prévia com o nome final de cada um (repetido vira "(1)").
        let mut existentes: std::collections::BTreeMap<String, BTreeSet<String>> =
            std::collections::BTreeMap::new();
        existentes.insert("foco".into(), self.ponte.nomes_perfis().into_iter().collect());
        existentes.insert(
            "prioridade".into(),
            self.ponte.nomes_prioridade().into_iter().collect(),
        );
        existentes.insert("cpu".into(), self.ponte.nomes_ajustes("cpu").into_iter().collect());
        existentes.insert(
            "configuracao".into(),
            self.ponte.nomes_ajustes("configuracao").into_iter().collect(),
        );
        let mut previa: Vec<String> = Vec::new();
        for exportacao in exportacoes {
            let tipo = exportacao.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
            let nome = exportacao.get("nome").and_then(|v| v.as_str()).unwrap_or("");
            let conjunto = existentes.entry(tipo.to_string()).or_default();
            let final_nome =
                modo_foco_core::export_import::nome_disponivel(nome, conjunto);
            conjunto.insert(final_nome.clone());
            let detalhe = match tipo {
                "foco" => crate::ponte::plural(
                    exportacao
                        .get("aplicativos")
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .unwrap_or(0),
                    "aplicativo fica aberto",
                    "aplicativos ficam abertos",
                ),
                "prioridade" => crate::ponte::plural(
                    exportacao
                        .get("niveis")
                        .and_then(|v| v.as_object())
                        .map(|o| o.len())
                        .unwrap_or(0),
                    "aplicativo com nível",
                    "aplicativos com nível",
                ),
                "geral" => format!(
                    "configurações, {}, seleções e última ativação",
                    crate::ponte::plural(
                        exportacao
                            .get("vinculos_processo")
                            .and_then(|v| v.as_object())
                            .map(|o| o.len())
                            .unwrap_or(0),
                        "vínculo",
                        "vínculos",
                    )
                ),
                _ => crate::ponte::plural(
                    exportacao
                        .get("ajustes")
                        .and_then(|v| v.as_object())
                        .map(|o| o.len())
                        .unwrap_or(0),
                    "ajuste",
                    "ajustes",
                ),
            };
            let repetido = if final_nome != nome {
                " (nome repetido: entra com esse nome novo; o seu fica como está)"
            } else {
                ""
            };
            previa.push(format!(
                "{} \"{final_nome}\" — {detalhe}{repetido}",
                Self::rotulo_tipo_perfil(tipo)
            ));
        }
        // Prévia da ponte: o que muda de verdade, com válvula
        // desligando em destaque. Backup geral sobrescreve
        // configurações/vínculos/seleções: nunca prometer o
        // contrário.
        let tem_geral = exportacoes
            .iter()
            .any(|e| e.get("tipo").and_then(|v| v.as_str()) == Some("geral"));
        // Alertas do core (válvula, percent, Tempo real) entram
        // no topo da lista, em destaque, antes de aplicar.
        let detalhe = self.ponte.previa_importacao(exportacoes, &previa_core.alertas);
        let (alertas, resto) = detalhe.split_at(previa_core.alertas.len().min(detalhe.len()));
        let mut previa_com_alertas: Vec<String> = alertas.to_vec();
        previa_com_alertas.extend(previa);
        previa_com_alertas.extend(resto.iter().cloned());
        let previa = previa_com_alertas;
        let texto_previa = if tem_geral {
            "Estes perfis vão entrar assim. O backup geral substitui suas configurações, vínculos e seleções atuais pelos do arquivo — confira o que muda abaixo."
        } else {
            "Estes perfis vão entrar assim. Nome repetido entra com nome novo; o seu fica como está."
        };
        let resultado = abrir(
            self.hwnd,
            Spec {
                titulo: "Importar perfis".to_string(),
                linhas: vec![
                    Linha::Paragrafo(texto_previa.to_string()),
                    Linha::Lista(previa),
                ],
                botoes: vec![
                    BotaoDlg::novo("Importar perfis", EstiloBotao::Primario),
                    BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
                ],
                padrao: 0,
                cancelar: Some(1),
                largura: 540,
                titulo_vermelho: false,
                sincronizar_oferta: false,
                ligadas: Vec::new(),
                exigir_marcado: false,
                caixas_obrigatorias: Vec::new(),
                acoes: vec![AcaoBotao::Fechar; 2],
            },
        );
        if resultado.map(|r| r.botao != 0).unwrap_or(true) {
            self.despertar();
            return;
        }
        let substituicoes = vec![false; exportacoes.len()];
        match self.ponte.aplicar_importacao(exportacoes, &substituicoes) {
            Ok(importados) => {
                self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
                self.reiniciar_marcao_prioridade();
                self.atualizar_listas();
                mensagem(
                    self.hwnd,
                    "Importar perfis",
                    &format!(
                        "{}.",
                        crate::ponte::plural(importados, "perfil importado", "perfis importados")
                    ),
                );
            }
            Err(erro) => mensagem_erro(self.hwnd, "Importar perfis", &erro),
        }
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
        if self.ponte.foco_ativo || self.ativando || self.modal_aberto() || self.cartao.is_some() || self.ponte.atualizando {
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
            "Saiu a versão {} (a sua é a {}). Atualizar fecha e reabre o Modo Foco na versão nova; seus perfis ficam como estão.",
            disponivel.versao, VERSAO
        );
        // Abrindo: sempre pergunta, sem "não perguntar mais".
        let mut botoes = vec![
            BotaoDlg::novo("Atualizar agora", EstiloBotao::Primario),
            BotaoDlg::novo("Agora não", EstiloBotao::Secundario),
        ];
        if !self.atualizacao_abertura {
            botoes.push(BotaoDlg::novo(
                "Não perguntar mais desta versão",
                EstiloBotao::Secundario,
            ));
        }
        let n_botoes = botoes.len();
        let escolha = abrir(
            self.hwnd,
            Spec {
                titulo: "Atualização disponível".to_string(),
                linhas: vec![Linha::Paragrafo(texto)],
                botoes,
                padrao: 0,
                cancelar: Some(1),
                largura: 440,
                titulo_vermelho: false,
                sincronizar_oferta: false,
                ligadas: Vec::new(),
                exigir_marcado: false,
                caixas_obrigatorias: Vec::new(),
                acoes: vec![AcaoBotao::Fechar; n_botoes],
            },
        )
        .map(|r| r.botao)
        .unwrap_or(1);
        let aceitar = match escolha {
            0 => true,
            2 => {
                self.ponte.silenciar_atualizacao(&disponivel.versao);
                false
            }
            _ => false,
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
        if self.ponte.foco_ativo || self.ativando || self.ponte.transicao_foco {
            mensagem(self.hwnd, "Atualização disponível", "Desative o foco para atualizar. Nada foi trocado.");
            return;
        }
        if self.ponte.atualizando {
            return;
        }
        self.ponte.atualizando = true;
        self.ponte
            .registrar("Baixando a atualização. O Modo Foco fecha e reabre sozinho na versão nova.");
        // Download fora da thread da janela, com timeout: a
        // janela continua viva e o resultado volta no tick.
        let disponivel = disponivel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.atualizacao_download_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(atualizacao::baixar_e_trocar(&disponivel));
        });
        self.layout_sujo = true;
        self.despertar();
    }

    // ---- ofertas e avisos da válvula ----------------------------------

    /// Aplicativo vinculado (ou jogo conhecido) abriu: pergunta o perfil.
    fn oferecer(&mut self, oferta: &Oferta) {
        self.mostrar();
        if self.ativando || self.ponte.transicao_foco || self.ponte.foco_ativo {
            return;
        }
        if oferta.jogo {
            // Jogo abriu: marca o jogo como permitido e entra no
            // caminho único com confirmação (nunca fecha o jogo).
            let oferta_jogo = Oferta {
                aplicativo: oferta.aplicativo.clone(),
                perfil: oferta.perfil.clone(),
                prioridade: oferta.prioridade.clone(),
                jogo: true,
            };
            match self.ponte.preparar_oferta(&oferta_jogo) {
                Ok(()) => self.alternar_foco(),
                Err(erro) => mensagem(self.hwnd, "Ativar foco", &erro),
            }
            self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
            self.sincronizar_bandeira();
            self.layout_sujo = true;
            self.despertar();
            return;
        }
        let nomes = self.ponte.nomes_perfis();
        let mapa = mapa_exibicao(&nomes, 30);
        let selecionado_foco = mapa
            .iter()
            .position(|(_, completo)| **completo == oferta.perfil)
            .unwrap_or(0);
        let mut opcoes_prio = vec!["Não ligar".to_string()];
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
                        "{} abriu. Ativar o foco com qual perfil? Depois eu confirmo o que vai fechar.",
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
                caixas_obrigatorias: Vec::new(),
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
            match self.ponte.preparar_oferta(&aceita) {
                Ok(()) => self.alternar_foco(),
                Err(erro) => mensagem(self.hwnd, "Ativar foco", &erro),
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
            &pendentes.join("\n\n"),
        );
        self.despertar();
    }

    // ---- listas, RAM, limitador, válvula ------------------------------

    /// Troca de aba (etapa 19): libera as listas das abas que
    /// fecharam e reconstrói a da aba que abriu, na hora.
    /// Marcação, pesquisa e ordenação moram fora das listas e
    /// não são tocadas.
    pub(crate) fn trocar_aba(&mut self, nova: usize) {
        self.aba = nova;
        self.ui.combo_aberto = None;
        super::combo::fechar();
        self.liberar_listas_fora_da_aba();
        let listas = crate::ponte::listas_da_aba(self.aba);
        if listas.foto || listas.prioridade {
            self.atualizar_listas();
        }
        if listas.cpu || listas.valvula {
            self.atualizar_cpu();
        }
        self.layout_sujo = true;
    }

    /// Libera lista que a aba atual não usa. Devolve os bytes
    /// retidos aproximados que saíram, para o registro declarar
    /// o ganho sem inflar.
    pub(crate) fn liberar_listas_fora_da_aba(&mut self) -> usize {
        let listas = crate::ponte::listas_da_aba(self.aba);
        let mut liberados = 0usize;
        if !listas.foto {
            if let Some(foto) = self.foto.take() {
                liberados += crate::ponte::bytes_linhas_foco(&foto.linhas)
                    + crate::ponte::bytes_linhas_prioridade(&foto.linhas_prioridade)
                    + foto.desempenho.capacity();
            }
            liberados += self.assinatura_lista.capacity();
            self.assinatura_lista = String::new();
        } else if let Some(foto) = &mut self.foto {
            // Na aba Foco/Perfis a cópia da Prioridade dentro da
            // foto não é usada: sai também.
            if !foto.linhas_prioridade.is_empty() {
                liberados += crate::ponte::bytes_linhas_prioridade(&foto.linhas_prioridade);
                foto.linhas_prioridade = Vec::new();
            }
        }
        if !listas.prioridade && !self.prioridade.is_empty() {
            liberados += crate::ponte::bytes_linhas_prioridade(&self.prioridade)
                + self.assinatura_prioridade.capacity();
            self.prioridade = Vec::new();
            self.assinatura_prioridade = String::new();
        }
        if !listas.cpu && !self.cpu_linhas.is_empty() {
            liberados += crate::ponte::bytes_linhas_texto(&self.cpu_linhas);
            self.cpu_linhas = Vec::new();
        }
        if !listas.valvula && !self.valvula_registro.is_empty() {
            liberados += crate::ponte::bytes_linhas_texto(&self.valvula_registro);
            self.valvula_registro = Vec::new();
        }
        if liberados > 0 {
            diagnostico(
                "listas liberadas",
                &format!("aba {} liberou cerca de {liberados} bytes de listas de abas fechadas", self.aba),
            );
        }
        liberados
    }

    /// Lista da aba Foco e da Prioridade, num snapshot cada; só redesenha
    /// se algo mudou (a lista não pisca nem pula). Etapa 19: aba
    /// que não usa lista nenhuma não lê processo à toa nem retém
    /// lista; ao voltar, reconstrói.
    pub(crate) fn atualizar_listas(&mut self) {
        let listas = crate::ponte::listas_da_aba(self.aba);
        if !listas.foto && !listas.prioridade {
            self.liberar_listas_fora_da_aba();
            return;
        }
        let mut foto = self.ponte.fotografar_lista();
        if listas.prioridade {
            // Prioridade sai da mesma foto do Foco: fonte única,
            // sem segunda leitura. Serviço de launcher entra só
            // nela (etapa 18). A foto em si não fica retida.
            let linhas_prioridade = std::mem::take(&mut foto.linhas_prioridade);
            drop(foto);
            self.foto = None;
            self.assinatura_lista = String::new();
            self.atualizar_prioridade(linhas_prioridade);
            return;
        }
        // Foco/Perfis: a cópia da Prioridade não fica retida.
        foto.linhas_prioridade = Vec::new();
        if !self.prioridade.is_empty() {
            self.prioridade = Vec::new();
            self.assinatura_prioridade = String::new();
        }
        let mut assinatura = crate::ponte::assinatura_linhas_foco(&foto.linhas);
        // Assinatura fina: a RAM de cada linha e os totais na
        // precisão que a tela mostra (0,1 MB), igual ao
        // Gerenciador. A faixa de 50 MB deixava o número até
        // cerca de 49 MB defasado.
        let mut valores: Vec<f64> = foto.linhas.iter().map(|l| l.memoria_mb).collect();
        valores.extend([foto.total_mb, foto.livre_mb, foto.oculto_mb]);
        assinatura.push_str(&crate::exibicao::assinatura_ram_fina(&valores));
        assinatura.push_str(&foto.desempenho);
        if assinatura != self.assinatura_lista || self.foto.is_none() {
            self.assinatura_lista = assinatura;
            self.foto = Some(foto);
            self.layout_sujo = true;
        }
    }

    /// Lista da aba Prioridade: os mesmos aplicativos da aba Foco
    /// (conhecidos e identificados ao vivo) mais serviço de
    /// launcher, derivados da mesma foto. Identificado nasce
    /// desmarcado, salvo nível já salvo
    /// no perfil; reconhecer não marca nem limita sozinho.
    fn atualizar_prioridade(&mut self, linhas: Vec<super::paginas::LinhaPrioridade>) {
        // Ordem da foto do Foco, sem reordenar por RAM aqui: a
        // ordenação da tela é escolha da pessoa, igual nas duas abas.
        let mut assinatura = crate::ponte::assinatura_linhas_prioridade(&linhas);
        let valores: Vec<f64> = linhas.iter().map(|l| l.memoria_mb).collect();
        assinatura.push_str(&crate::exibicao::assinatura_ram_fina(&valores));
        if assinatura != self.assinatura_prioridade {
            self.assinatura_prioridade = assinatura;
            let conhecidos: BTreeSet<String> = linhas.iter().map(|l| l.lower.clone()).collect();
            // Quem sumiu da lista sai das marcações; quem ficou mantém.
            self.ui.prioridade_marcados.retain(|k, _| conhecidos.contains(k));
            self.ui.prioridade_niveis.retain(|k, _| conhecidos.contains(k));
            // Aplicativo que abre depois entra ja marcado se estiver
            // no perfil selecionado, no nivel salvo dele.
            let niveis_salvos = self.ponte.niveis_prioridade();
            for linha in &linhas {
                self.ui.prioridade_marcados.entry(linha.lower.clone()).or_insert_with(|| niveis_salvos.contains_key(&linha.lower));
                self.ui.prioridade_niveis.entry(linha.lower.clone()).or_insert_with(|| niveis_salvos.get(&linha.lower).cloned().unwrap_or_else(|| "Alta".to_string()));
            }
            self.prioridade = linhas;
            self.layout_sujo = true;
        }
    }

    pub(crate) fn atualizar_ram(&mut self) {
        let ram = self.ponte.ram_status();
        // Só redesenha quando o número exibido muda (1 casa/%):
        // variação invisível não causa relayout completo.
        let assinatura = match ram {
            Some(r) => modo_foco_win::puro_ui::assinatura_ram(
                r.usado_gb,
                r.total_gb,
                r.livre_gb,
                r.carga_percent,
            ),
            None => String::new(),
        };
        if assinatura != self.ram_assinatura {
            self.ram_assinatura = assinatura;
            self.ram = ram;
            self.despertar_visual();
        }
    }

    /// Listas do Limitador e da Válvula: cada uma só é montada e
    /// retida na aba dela (etapa 19).
    pub(crate) fn atualizar_cpu(&mut self) {
        let listas = crate::ponte::listas_da_aba(self.aba);
        if listas.cpu {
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
        }
        if listas.valvula {
            let registro = linhas_registro_valvula(&self.ponte.config);
            if registro != self.valvula_registro {
                self.valvula_registro = registro;
                self.layout_sujo = true;
            }
        }
        if !listas.cpu || !listas.valvula {
            self.liberar_listas_fora_da_aba();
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
                if let Err(erro) = self.ponte.concluir_ativacao(plano, fechados) {
                    mensagem(self.hwnd, "Ativar foco", &erro);
                }
                self.sincronizar_bandeira();
                self.layout_sujo = true;
            }
        }
        if self.ponte.processar_eventos() {
            self.layout_sujo = true;
            self.sincronizar_bandeira();
        }
        // Toda volta do relógio: caixa fora de foco mostra o valor
        // salvo vigente, sempre. Caixa vazia com valor selecionado
        // é defeito (visto em 2026-12-30 no campo de MB).
        self.sincronizar_campos();
        // Bandeira e atalho global.
        let mut eventos = Vec::new();
        for rx in &self.eventos_bandeja {
            while let Ok(e) = rx.try_recv() {
                eventos.push(e);
            }
        }
        // Com diálogo aberto (ou saindo), todo evento de
        // bandeja/atalho é descartado por igual: não executa
        // atrás do modal nem fica guardado para depois. Sem
        // modal, o menu inteiro executa (filtro testado em
        // puro_ui; a condição invertida aqui matava o menu).
        let eventos = modo_foco_win::puro_ui::eventos_bandeja_para_executar(
            eventos,
            self.modal_aberto(),
            self.sair,
        );
        for evento in eventos {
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
            // Sair destruiu a janela: o resto do lote não roda
            // sobre HWND morto.
            if self.sair {
                self.em_tick = false;
                return;
            }
        }
        // Segunda instância pediu para mostrar a janela. Com
        // modal, o sinal é descartado, não executado depois.
        let sinal = self.ponte.pasta_dados.join("mostrar-janela.txt");
        if sinal.exists() {
            let _ = std::fs::remove_file(&sinal);
            if !modo_foco_win::puro_ui::evento_bandeja_descartar(
                self.modal_aberto(),
                self.sair,
            ) {
                self.mostrar();
            }
        }
        // Aviso da pasta de dados (migração), como o Python (400 ms).
        if self.ticks == 2 {
            if let Some(aviso) = self.ponte.aviso_pasta.clone() {
                mensagem(self.hwnd, "Pasta de dados", &aviso);
            }
        }
        // Download da atualização terminou fora da janela.
        if let Some(rx) = &self.atualizacao_download_rx {
            if let Ok(resultado) = rx.try_recv() {
                self.atualizacao_download_rx = None;
                match resultado {
                    Ok(()) => {
                        self.ponte.saiu = true;
                        self.sair = true;
                    }
                    Err(erro) => {
                        self.ponte.atualizando = false;
                        mensagem(self.hwnd, "Atualização", &erro);
                    }
                }
                self.layout_sujo = true;
            }
        }
        // Falha de gravação do salvar automático avisa na tela.
        if !self.modal_aberto() {
            if let Some(erro) = self.ponte.tomar_erro_gravacao() {
                mensagem_erro(self.hwnd, "Guardar no computador", &erro);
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
        // Listas e registro. Etapa 19: lista de aba fechada sai
        // mesmo quando a troca veio do assistente ou da bandeja.
        self.liberar_listas_fora_da_aba();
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
        // Catálogo de jogos: permissão uma vez só (só com URL
        // configurada, sem foco/jogo) e atualização semanal silenciosa.
        // Não só num tick único: se foco/modal estavam na frente,
        // tenta de novo a cada minuto até conseguir perguntar/baixar.
        if self.ticks >= 40 && self.ticks % 240 == 40
            && !self.ponte.foco_ativo && !self.ativando
            && self.cartao.is_none() && !self.modal_aberto() {
            if self.ponte.catalogo_precisa_permissao() {
                let permitido = confirmar_botoes(
                    self.hwnd,
                    "Catálogo de jogos",
                    "Posso atualizar a lista de jogos sozinho, no máximo uma vez por semana e nunca durante o foco ou com jogo aberto?",
                    "Permitir",
                    "Não permitir",
                );
                self.ponte.definir_catalogo_permissao(permitido);
            }
            self.ponte.talvez_atualizar_catalogo();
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

thread_local! {
    static APLICAR_COMBO: std::cell::RefCell<Option<Box<dyn FnOnce(&mut Janela, String)>>> = const { std::cell::RefCell::new(None) };
}

