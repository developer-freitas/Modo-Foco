//! Assistente, atalho, cópias antigas, importar/exportar, limpar e desinstalar.

use super::*;

impl EstadoPonte {
    /// Itens do assistente para esta abertura (tudo na instalação pura,
    /// só o novo na atualização). Vazio = nada a apresentar.
    pub fn itens_assistente(&self) -> Vec<&'static modo_foco_core::data::EtapaAssistente> {
        let apresentada = self
            .config
            .get("assistente_versao_apresentada")
            .and_then(|v| v.as_str());
        if self.instalacao_pura {
            return etapas_assistente(None, true);
        }
        match apresentada {
            Some(versao) if !versao.is_empty() => etapas_assistente(Some(versao), false),
            // Usava antes do assistente existir: apresenta desde a 1.13.
            _ => etapas_assistente(Some("1.13.0.0"), false),
        }
    }

    pub fn concluir_assistente(&mut self, itens: &[&modo_foco_core::data::EtapaAssistente]) {
        let versao = versao_apresentada_apos(itens, VERSION);
        self.definir_config("assistente_versao_apresentada", json!(versao));
    }

    pub fn rever_assistente(&self) -> Vec<&'static modo_foco_core::data::EtapaAssistente> {
        etapas_assistente(None, true)
    }

    /// Atalho na Área de Trabalho ou fixado já existe? (pergunta do
    /// cartão só aparece sem nenhum dos dois, igual ao Python.)
    pub fn atalho_existe(&self) -> bool {
        let mut candidatos: Vec<PathBuf> = Vec::new();
        if let Some(area) = modo_foco_win::pasta_area_trabalho() {
            candidatos.push(area.join("Modo Foco.lnk"));
        }
        if let Some(fixados) = modo_foco_win::pasta_atalhos_fixados() {
            candidatos.push(fixados.join("Modo Foco.lnk"));
        }
        candidatos.iter().any(|c| c.exists())
    }

    pub fn nao_perguntar_atalho(&self) -> bool {
        self.config_bool("nao_perguntar_atalho", false)
    }

    pub fn definir_nao_perguntar_atalho(&mut self) {
        self.definir_config_bool("nao_perguntar_atalho", true);
    }

    /// Cria o atalho na Área de Trabalho (WScript.Shell via PowerShell,
    /// igual ao Python; caminho por variável de ambiente, sem injeção).
    pub fn criar_atalho(&mut self) -> bool {
        let Some(area) = modo_foco_win::pasta_area_trabalho() else {
            return false;
        };
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let destino = area.join("Modo Foco.lnk");
        let ok = criar_atalho_lnk(&destino, &exe, &self.pasta_app);
        if ok {
            self.registrar("Atalho criado na Área de Trabalho.");
        }
        ok
    }

    /// Cópias antigas na pasta do aplicativo que ainda pedem pergunta
    /// (assinatura mantida não pergunta de novo).
    pub fn copias_antigas_pendentes(&self) -> Vec<String> {
        if self.foco_ativo {
            return Vec::new();
        }
        let copias = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        if copias.is_empty() {
            return Vec::new();
        }
        let assinaturas = assinaturas_copias(&self.pasta_app, &copias);
        let mantidas: Vec<Value> = self
            .config
            .get("copias_antigas_mantidas")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if !assinaturas.is_empty()
            && assinaturas.iter().all(|a| mantidas.contains(a))
        {
            return Vec::new();
        }
        copias
    }

    pub fn excluir_copias_antigas(&mut self) -> bool {
        let copias = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        if copias.is_empty() || self.foco_ativo {
            return false;
        }
        let caminhos: Vec<PathBuf> = copias.iter().map(|n| self.pasta_app.join(n)).collect();
        let ok = modo_foco_win::enviar_para_lixeira(&caminhos);
        if ok {
            self.registrar("Cópias antigas mandadas para a Lixeira.");
        }
        ok
    }

    pub fn manter_copias_antigas(&mut self) {
        let copias = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        let assinaturas = assinaturas_copias(&self.pasta_app, &copias);
        self.definir_config("copias_antigas_mantidas", json!(assinaturas));
    }

    // ---- exportar e importar -------------------------------------

    /// Exportações prontas de todos os perfis (foco e prioridade),
    /// do jeito salvo; marcação mexida sem salvar não vai.
    pub fn exportacoes_disponiveis(&self) -> Vec<(String, String, Value)> {
        // (tipo, nome, exportação)
        let mut saida: Vec<(String, String, Value)> = Vec::new();
        for (nome, aplicativos) in &self.perfis {
            let prioridades = prioridades_ligadas_ao_perfil(&self.dados_prioridade, nome);
            let vinculados: Vec<String> = self
                .vinculos
                .iter()
                .filter(|(_, perfil)| *perfil == nome)
                .map(|(exe, _)| exe.clone())
                .collect();
            saida.push((
                "foco".to_string(),
                nome.clone(),
                montar_exportacao_foco(nome, aplicativos, &prioridades, &vinculados),
            ));
        }
        if let Some(perfis) = self
            .dados_prioridade
            .get("profiles")
            .and_then(|v| v.as_object())
        {
            for (nome, niveis_valor) in perfis {
                let niveis: BTreeMap<String, String> = niveis_valor
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(exe, nivel)| {
                                nivel.as_str().map(|n| (exe.clone(), n.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let focos: Vec<String> = self
                    .dados_prioridade
                    .get("links")
                    .and_then(|v| v.as_object())
                    .map(|links| {
                        links
                            .iter()
                            .filter(|(_, lista)| {
                                lista
                                    .as_array()
                                    .map(|itens| {
                                        itens.iter().any(|i| i.as_str() == Some(nome.as_str()))
                                    })
                                    .unwrap_or(false)
                            })
                            .map(|(foco, _)| foco.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                saida.push((
                    "prioridade".to_string(),
                    nome.clone(),
                    montar_exportacao_prioridade(nome, &niveis, &focos),
                ));
            }
        }
        saida
    }

    /// Grava as exportações marcadas: juntas num arquivo só ou um por
    /// perfil, na pasta escolhida. Devolve os arquivos criados.
    pub fn exportar(
        &mut self,
        marcados: &[(String, String)],
        juntar: bool,
        pasta_destino: &Path,
        substituir_existentes: bool,
    ) -> Result<Vec<PathBuf>, String> {
        let disponiveis = self.exportacoes_disponiveis();
        let escolhidas: Vec<Value> = disponiveis
            .iter()
            .filter(|(tipo, nome, _)| {
                marcados.iter().any(|(t, n)| t == tipo && n == nome)
            })
            .map(|(_, _, exportacao)| exportacao.clone())
            .collect();
        if escolhidas.is_empty() {
            return Err("Marque pelo menos um perfil para exportar.".to_string());
        }
        let mut criados: Vec<PathBuf> = Vec::new();
        if juntar {
            let nome = "modo-foco-perfis.json";
            let destino = pasta_destino.join(nome);
            if !gravar_json(&destino, &montar_exportacao_perfis(escolhidas)) {
                return Err("Não consegui gravar o arquivo de perfis.".to_string());
            }
            criados.push(destino);
        } else {
            let existentes: Vec<String> = std::fs::read_dir(pasta_destino)
                .map(|itens| {
                    itens
                        .filter_map(|i| i.ok())
                        .map(|i| i.file_name().to_string_lossy().to_string())
                        .collect()
                })
                .unwrap_or_default();
            let nomes = nomes_arquivos_exportacao(&escolhidas, &existentes, substituir_existentes);
            for (exportacao, nome) in escolhidas.iter().zip(nomes.iter()) {
                let destino = pasta_destino.join(nome);
                if !gravar_json(&destino, exportacao) {
                    return Err(format!("Não consegui gravar {nome}."));
                }
                criados.push(destino);
            }
        }
        self.registrar(&format!(
            "Exportado: {} arquivo(s) de perfil.",
            criados.len()
        ));
        Ok(criados)
    }

    /// Valida um arquivo de importação sem tocar em nada. Devolve as
    /// exportações normalizadas e quais nomes já existem (para a
    /// pergunta substituir/guardar os dois, perfil por perfil).
    pub fn validar_importacao_arquivo(
        &self,
        caminho: &Path,
    ) -> Result<Vec<Value>, String> {
        if self.foco_ativo {
            return Err(
                "Desative o foco para importar perfil.".to_string(),
            );
        }
        let tamanho = std::fs::metadata(caminho)
            .map(|m| m.len() as usize)
            .unwrap_or(usize::MAX);
        if tamanho > LIMITE_ARQUIVO_PERFIL_BYTES {
            return Err("Arquivo grande demais para ser perfil do Modo Foco.".to_string());
        }
        let texto = std::fs::read_to_string(caminho)
            .map_err(|_| "Não consegui ler esse arquivo.".to_string())?;
        let dados: Value = json_de_texto(&texto)
            .ok_or_else(|| "Esse arquivo não é um perfil do Modo Foco.".to_string())?;
        let foco_existentes: BTreeSet<String> =
            self.perfis.iter().map(|(n, _)| n.clone()).collect();
        let prio_existentes: BTreeSet<String> =
            self.nomes_prioridade().into_iter().collect();
        validar_importacoes(&dados, &foco_existentes, &prio_existentes)
    }

    /// Aplica a importação já validada e decidida (substituir ou
    /// guardar os dois, na mesma ordem das exportações).
    pub fn aplicar_importacao(&mut self, exportacoes: &[Value], substituicoes: &[bool]) {
        let perfis_valor = perfis_para_valor(&self.perfis);
        let (finais, novos_perfis, nova_prioridade, novos_vinculos) = aplicar_importacoes(
            exportacoes,
            &perfis_valor,
            &self.dados_prioridade,
            substituicoes,
            &self.vinculos,
        );
        self.perfis = perfis_de_valor(&novos_perfis);
        self.dados_prioridade = migrate_priority_data(&nova_prioridade);
        self.vinculos = novos_vinculos;
        self.salvar_perfis();
        self.salvar_prioridades();
        self.salvar_vinculos();
        let nomes: Vec<String> = finais.iter().map(|(_, nome)| nome.clone()).collect();
        if let Some((_, nome)) = finais.iter().rev().find(|(tipo, _)| tipo == "foco") {
            let nome = nome.clone();
            self.selecionar_perfil(&nome);
        }
        if let Some((_, nome)) = finais.iter().rev().find(|(tipo, _)| tipo == "prioridade") {
            let nome = nome.clone();
            self.selecionar_prioridade(&nome);
        }
        self.registrar(&format!("Importado: {}.", nomes.join(", ")));
        self.enviar_config_trabalhador();
    }

    // ---- limpar e desinstalar ------------------------------------

    /// Limpar perfis e configurações: só arquivos de dados conhecidos
    /// vão para a Lixeira; o aplicativo continua instalado e fecha
    /// para abrir limpo. Com foco ativo, não apaga nada.
    pub fn limpar_dados(&mut self) -> Result<(), String> {
        if self.foco_ativo {
            return Err("Desative o foco para limpar.".to_string());
        }
        let plano = plano_limpeza_dados(&self.pasta_dados, Some(&self.pasta_app));
        if plano.is_empty() {
            return Ok(());
        }
        if modo_foco_win::enviar_para_lixeira(&plano) {
            self.saiu = true;
            Ok(())
        } else {
            Err("O Windows recusou mandar para a Lixeira; nada foi apagado.".to_string())
        }
    }

    /// Desinstalar: dados e atalhos conhecidos para a Lixeira agora,
    /// conferidos; executável conhecido sai depois de fechar, por
    /// ajudante. Com foco ativo, não apaga nada.
    pub fn desinstalar(&mut self) -> Result<(), String> {
        if self.foco_ativo {
            return Err("Desative o foco para desinstalar.".to_string());
        }
        let mut atalhos: Vec<PathBuf> = Vec::new();
        if let Some(area) = modo_foco_win::pasta_area_trabalho() {
            atalhos.push(area.join("Modo Foco.lnk"));
        }
        if let Some(fixados) = modo_foco_win::pasta_atalhos_fixados() {
            atalhos.push(fixados.join("Modo Foco.lnk"));
        }
        let plano = plano_desinstalacao(&self.pasta_dados, &atalhos, Some(&self.pasta_app));
        if !plano.is_empty() && !modo_foco_win::enviar_para_lixeira(&plano) {
            return Err("O Windows recusou mandar para a Lixeira; nada foi apagado.".to_string());
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(alvo) = executavel_para_desinstalar(&exe) {
                atualizacao::agendar_remocao_executavel(&alvo);
            }
        }
        self.saiu = true;
        Ok(())
    }

    // ---- atualização ---------------------------------------------

    /// Conferência ao abrir: pergunta Sim/Não, sem silenciar.

    /// Conferência periódica com o aplicativo aberto: respeita opção,
    /// intervalo, silêncio da versão e foco desligado.

    pub fn silenciar_atualizacao(&mut self, versao: &str) {
        self.definir_config("atualizacao_silenciada_ate", json!(versao));
    }

    /// Baixa e troca o executável com permissão já dada; fecha o
    /// aplicativo e reabre na versão nova. Perfis intocados.

    /// Encerra a trabalhadora (sair de verdade pelo menu do ícone).
    pub fn encerrar(&mut self) {
        if let Some(tx) = &self.trabalhador {
            let _ = tx.send(ComandoTrabalhador::Parar);
        }
        self.saiu = true;
    }
}

/// Assinaturas (nome:tamanho:data) das cópias antigas, para não
/// perguntar de novo das mesmas cópias mantidas.
pub(crate) fn assinaturas_copias(pasta_app: &Path, copias: &[String]) -> Vec<Value> {
    copias
        .iter()
        .filter_map(|nome| {
            let caminho = pasta_app.join(nome);
            let meta = std::fs::metadata(&caminho).ok()?;
            let modificado_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            Some(json!([nome, meta.len(), modificado_ns]))
        })
        .collect()
}

/// Cria .lnk via WScript.Shell (PowerShell), caminhos por variável de
/// ambiente para nome com aspas não virar comando.
pub(crate) fn criar_atalho_lnk(destino: &Path, alvo: &Path, pasta_trabalho: &Path) -> bool {
    #[cfg(windows)]
    {
        let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:MF_LNK);\
                      $s.TargetPath=$env:MF_ALVO;$s.WorkingDirectory=$env:MF_PASTA;\
                      $s.Description='Modo Foco';$s.Save()";
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("MF_LNK", destino)
            .env("MF_ALVO", alvo)
            .env("MF_PASTA", pasta_trabalho)
            .status()
            .map(|s| s.success() && destino.exists())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (destino, alvo, pasta_trabalho);
        false
    }
}
