//! Assistente, atalho, cópias antigas, importar/exportar, limpar e desinstalar.

use super::*;
use modo_foco_core::export_import::montar_exportacao_geral_completa;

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
        if self.transicao_bloqueia("concluí o assistente") {
            return;
        }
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
        if self.transicao_bloqueia("mudei a configuração") {
            return;
        }
        self.definir_config_bool("nao_perguntar_atalho", true);
    }

    /// Cria o atalho na Área de Trabalho (WScript.Shell via PowerShell,
    /// igual ao Python; caminho por variável de ambiente, sem injeção).
    pub fn criar_atalho(&mut self) -> bool {
        if self.transicao_bloqueia("criei o atalho") {
            return false;
        }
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
    pub fn copias_antigas_pendentes(&mut self) -> Vec<String> {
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
            self.copias_confirmadas = None;
            return Vec::new();
        }
        // Esta é a lista mostrada; executar usa ela, não outra.
        self.copias_confirmadas = Some(copias.clone());
        copias
    }

    pub fn excluir_copias_antigas(&mut self) -> bool {
        if self.transicao_bloqueia("mandei cópias para a Lixeira") {
            return false;
        }
        // Executa a lista confirmada; cópia que apareceu depois
        // da confirmação não entra. Sem lista confirmada, nada.
        let Some(confirmadas) = self.copias_confirmadas.take() else {
            return false;
        };
        let ainda_antigas = copias_antigas_para_limpar(
            &self.pasta_app,
            self.pasta_usuario.as_deref(),
            Some(&self.pasta_dados),
            self.foco_ativo,
        );
        let copias: Vec<String> = confirmadas
            .into_iter()
            .filter(|nome| ainda_antigas.contains(nome))
            .collect();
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
        if self.transicao_bloqueia("mantive as cópias antigas") {
            return;
        }
        // Mesmo contrato do excluir: só a lista mostrada e
        // confirmada; sem lista, não recalcula nem grava nada.
        let Some(copias) = self.copias_confirmadas.take() else {
            return;
        };
        let assinaturas = assinaturas_copias(&self.pasta_app, &copias);
        self.definir_config("copias_antigas_mantidas", json!(assinaturas));
    }

    // ---- exportar e importar -------------------------------------

    /// Exportações prontas de todos os perfis (foco, prioridade, CPU
    /// e configuração),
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
                montar_exportacao_foco_completa(
                    nome,
                    aplicativos,
                    &prioridades,
                    &vinculados,
                    self.pasta_do_perfil(nome).as_deref(),
                    self.ligado_ao_foco("cpu", nome).as_deref(),
                    self.ligado_ao_foco("configuracao", nome).as_deref(),
                ),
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
        for tipo in ["cpu", "configuracao"] {
            for nome in self.nomes_ajustes(tipo) {
                let focos: Vec<String> = self
                    .focos_ligados(tipo, &nome)
                    .into_iter()
                    .map(|(foco, _)| foco)
                    .collect();
                saida.push((
                    tipo.to_string(),
                    nome.clone(),
                    montar_exportacao_ajustes(tipo, &nome, &self.ajustes_do_perfil(tipo, &nome), &focos),
                ));
            }
        }
        saida
    }

    /// Exportações do backup de tudo: todos os perfis mais o
    /// geral (configurações, vínculos, seleções, catálogo e
    /// última ativação). Backup de tudo é tudo mesmo.
    pub fn exportacoes_backup(&self) -> Vec<(String, String, Value)> {
        let mut saida = self.exportacoes_disponiveis();
        let mut ajustes = Map::new();
        for tipo in ["cpu", "configuracao"] {
            if let Some(obj) = self.ajustes_atuais(tipo).as_object() {
                for (k, v) in obj {
                    ajustes.insert(k.clone(), v.clone());
                }
            }
        }
        saida.push((
            "geral".to_string(),
            "Configurações e vínculos".to_string(),
            // Backup de tudo leva tudo: URL do catálogo, versão
            // do assistente apresentada e atualização silenciada
            // junto do geral.
            montar_exportacao_geral_completa(
                &Value::Object(ajustes),
                &self.vinculos,
                Some(&self.perfil_atual),
                Some(&self.prioridade_selecionada()),
                self.catalogo_permissao(),
                self.ultima_ativacao.as_ref(),
                self.config.get("catalogo_url").and_then(|v| v.as_str()),
                self.config
                    .get("assistente_versao_apresentada")
                    .and_then(|v| v.as_str()),
                self.config
                    .get("atualizacao_silenciada_ate")
                    .and_then(|v| v.as_str()),
            ),
        ));
        saida
    }

    /// Exporta os marcados num arquivo só. Devolve quantos foram
    /// gravados de verdade (não quantos estavam marcados).
    pub fn exportar_para_arquivo(
        &mut self,
        marcados: &[(String, String)],
        caminho: &Path,
        backup: bool,
    ) -> Result<usize, String> {
        if self.foco_ativo {
            // Durante o foco a configuração pode ser a temporária
            // do perfil ligado: exportar capturaria o temporário
            // como se fosse o permanente.
            return Err(
                "Desative o foco para exportar: durante o foco as configurações podem ser as temporárias do perfil ligado. Nada foi gravado."
                    .to_string(),
            );
        }
        let disponiveis = if backup {
            self.exportacoes_backup()
        } else {
            self.exportacoes_disponiveis()
        };
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let faltando: Vec<String> = marcados
            .iter()
            .filter(|(t, n)| !disponiveis.iter().any(|(tipo, nome, _)| tipo == t && nome == n))
            .map(|(_, n)| n.clone())
            .collect();
        if !faltando.is_empty() {
            return Err(format!(
                "Não exportei: {} não existe mais. Nada foi gravado.",
                faltando.join(", ")
            ));
        }
        let escolhidas: Vec<Value> = disponiveis
            .iter()
            .filter(|(tipo, nome, _)| marcados.iter().any(|(t, n)| t == tipo && n == nome))
            .map(|(_, _, e)| e.clone())
            .collect();
        if escolhidas.is_empty() {
            return Err("Selecione pelo menos um perfil para exportar.".to_string());
        }
        let gravados = escolhidas.len();
        if !gravar_json(caminho, &montar_exportacao_perfis(escolhidas)) {
            return Err("Não consegui gravar o arquivo de perfis. Confira a pasta e tente de novo.".to_string());
        }
        self.registrar(&format!("Exportado: {} num arquivo só.", plural(gravados, "perfil", "perfis")));
        Ok(gravados)
    }

    /// Valida um arquivo de importação sem tocar em nada. Devolve
    /// a prévia do core: exportações normalizadas + alertas
    /// obrigatórios (válvula desligando, percent alto, Tempo
    /// real) para a tela mostrar em destaque antes de aplicar.
    pub fn validar_importacao_arquivo(
        &self,
        caminho: &Path,
    ) -> Result<PreviaImportacao, String> {
        if self.foco_ativo {
            return Err(
                "Desative o foco para importar perfis. Nada foi importado.".to_string(),
            );
        }
        let tamanho = std::fs::metadata(caminho)
            .map(|m| m.len() as usize)
            .unwrap_or(usize::MAX);
        if tamanho > LIMITE_ARQUIVO_PERFIL_BYTES {
            return Err("Arquivo grande demais para ser perfil do Modo Foco. Nada foi importado.".to_string());
        }
        let texto = std::fs::read_to_string(caminho)
            .map_err(|_| "Não consegui ler esse arquivo. Nada foi importado.".to_string())?;
        let dados: Value = json_de_texto(&texto)
            .ok_or_else(|| "Esse arquivo não é um perfil do Modo Foco. Nada foi importado.".to_string())?;
        let foco_existentes: BTreeSet<String> =
            self.perfis.iter().map(|(n, _)| n.clone()).collect();
        let prio_existentes: BTreeSet<String> =
            self.nomes_prioridade().into_iter().collect();
        let cpu_existentes: BTreeSet<String> = self.nomes_ajustes("cpu").into_iter().collect();
        let config_existentes: BTreeSet<String> =
            self.nomes_ajustes("configuracao").into_iter().collect();
        validar_importacoes_completa_com_alertas(
            &dados,
            &foco_existentes,
            &prio_existentes,
            &cpu_existentes,
            &config_existentes,
        )
    }

    /// Prévia do que a importação muda, para a tela mostrar
    /// antes de aplicar (a exibição mora na win_ui; o dado sai
    /// pronto daqui). Alertas do core vêm primeiro, em
    /// destaque: válvula desligando, percent alto da válvula e
    /// prioridade Tempo real nunca entram em silêncio.
    pub fn previa_importacao(
        &self,
        exportacoes: &[Value],
        alertas: &[String],
    ) -> Vec<String> {
        let mut linhas: Vec<String> = alertas
            .iter()
            .map(|alerta| format!("ATENÇÃO: {alerta}"))
            .collect();
        for exportacao in exportacoes {
            let tipo = exportacao.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
            let nome = exportacao.get("nome").and_then(|v| v.as_str()).unwrap_or("");
            match tipo {
                "geral" => linhas.extend(linhas_previa_geral(&self.config, exportacao)),
                "cpu" | "configuracao" => {
                    let ajustes = exportacao.get("ajustes").cloned().unwrap_or_else(|| json!({}));
                    let rotulo = if tipo == "cpu" { "CPU" } else { "configuração" };
                    linhas.push(format!("Perfil de {rotulo} \"{nome}\":"));
                    if tipo == "cpu" {
                        linhas.extend(super::perfis_extras::linhas_ajustes_cpu(&ajustes));
                    } else {
                        linhas.extend(super::perfis_extras::linhas_ajustes_configuracao(&ajustes));
                    }
                }
                "foco" => linhas.push(format!("Perfil de foco \"{nome}\" entra ou substitui o de mesmo nome.")),
                "prioridade" => linhas.push(format!("Perfil de prioridade \"{nome}\" entra ou substitui o de mesmo nome.")),
                _ => {}
            }
        }
        linhas
    }

    /// Aplica a importação já validada. Devolve quantos entraram
    /// de verdade. Não troca o perfil selecionado em silêncio:
    /// seleção só muda se o backup geral trouxer seleção válida.
    pub fn aplicar_importacao(
        &mut self,
        exportacoes: &[Value],
        substituicoes: &[bool],
    ) -> Result<usize, String> {
        if self.foco_ativo || self.transicao_foco {
            return Err("Desative o foco para importar perfis. Nada foi importado.".into());
        }
        // Revalida entre prévia e aplicar: o que mudou no meio
        // (perfil criado/excluído, dado torto) não entra calado.
        // Aplica o vetor REVALIDADO (normalizado: STEAM.EXE vira
        // steam.exe), não o original da prévia.
        let revalidadas = {
            let arquivo = montar_exportacao_perfis(exportacoes.to_vec());
            let foco_existentes: BTreeSet<String> =
                self.perfis.iter().map(|(n, _)| n.clone()).collect();
            let prio_existentes: BTreeSet<String> =
                self.nomes_prioridade().into_iter().collect();
            let cpu_existentes: BTreeSet<String> =
                self.nomes_ajustes("cpu").into_iter().collect();
            let config_existentes: BTreeSet<String> =
                self.nomes_ajustes("configuracao").into_iter().collect();
            validar_importacoes_completa_com_alertas(
                &arquivo,
                &foco_existentes,
                &prio_existentes,
                &cpu_existentes,
                &config_existentes,
            )?
            .exportacoes
        };
        let exportacoes = &revalidadas;
        let valvula_antes = valvula_ligada(&self.config);
        let perfis_valor = perfis_para_valor(&self.perfis);
        let extras = self.extras_perfis();
        let (finais, novos_perfis, nova_prioridade, novos_vinculos, novos_extras, geral) =
            aplicar_importacoes_completa(
                exportacoes,
                &perfis_valor,
                &self.dados_prioridade,
                substituicoes,
                &self.vinculos,
                &extras,
            );
        // `finais` vazio é recusa do core (listas de tamanhos
        // diferentes, dois backups gerais): erro claro e nada
        // aplicado — nem perfil, nem config, nem arquivo gravado.
        if finais.is_empty() {
            return Err(
                "Não importei: a lista de perfis não confere (pode trazer dois backups gerais ou estar incompleta). Nada foi importado."
                    .into(),
            );
        }
        self.perfis = perfis_de_valor(&novos_perfis);
        self.dados_prioridade = migrate_priority_data(&nova_prioridade);
        self.vinculos = novos_vinculos;
        let mut gravou = self.salvar_perfis();
        gravou &= self.salvar_prioridades();
        gravou &= self.salvar_vinculos();
        gravou &= self.aplicar_extras_perfis(&novos_extras);
        if geral.is_object() && !geral.as_object().map(|o| o.is_empty()).unwrap_or(true) {
            if let Some(ajustes) = geral.get("ajustes").and_then(|v| v.as_object()) {
                if let Some(obj) = self.config.as_object_mut() {
                    for (chave, valor) in ajustes {
                        obj.insert(chave.clone(), valor.clone());
                    }
                }
            }
            if let Some(permissao) = geral.get("catalogo_permissao") {
                if let Some(obj) = self.config.as_object_mut() {
                    if permissao.is_null() {
                        obj.remove("catalogo_permissao");
                    } else {
                        obj.insert("catalogo_permissao".into(), permissao.clone());
                    }
                }
            }
            gravou &= self.salvar_config();
            if let Some(ultima) = geral.get("ultima_ativacao") {
                // Última ativação do backup é só registro: campo
                // fora do padrão (caminho plantado etc.) não entra.
                match sanitizar_ultima_ativacao(ultima) {
                    Some(limpa) => {
                        if gravar_json(&self.pasta_dados.join("ultima-ativacao.json"), &limpa) {
                            self.ultima_ativacao = Some(limpa);
                        } else {
                            gravou = false;
                        }
                    }
                    None => {
                        self.registrar("O registro da última ativação do backup estava fora do padrão e não foi importado.");
                    }
                }
            }
            // Backup completo restaura também URL do catálogo,
            // versão do assistente e atualização silenciada.
            for campo in [
                "catalogo_url",
                "assistente_versao_apresentada",
                "atualizacao_silenciada_ate",
            ] {
                if let Some(valor) = geral.get(campo).and_then(|v| v.as_str()) {
                    if let Some(obj) = self.config.as_object_mut() {
                        obj.insert(campo.to_string(), json!(valor));
                    }
                }
            }
            gravou &= self.salvar_config();
            // Objeto da válvula atualizado na hora, igual ao
            // definir_valvula: não espera a trabalhadora receber
            // a configuração para a válvula nova valer.
            self.valvula
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .atualizar_config(
                    valvula_ligada(&self.config),
                    valvula_cpu_percent(&self.config),
                );
            if valvula_antes && !valvula_ligada(&self.config) {
                self.registrar("Atenção: o perfil importado desligou a válvula de escape.");
            }
            if let Some(nome) = geral.get("perfil_foco_selecionado").and_then(|v| v.as_str()) {
                if self.perfis.iter().any(|(n, _)| n == nome) {
                    self.selecionar_perfil(nome);
                }
            }
            if let Some(nome) = geral
                .get("perfil_prioridade_selecionada")
                .and_then(|v| v.as_str())
            {
                if self.nomes_prioridade().iter().any(|n| n == nome) {
                    self.selecionar_prioridade(nome);
                }
            }
        }
        // Seleção atual continua existindo? Se o perfil atual
        // sumiu numa substituição, volta para o primeiro avisando.
        if !self.perfis.iter().any(|(n, _)| n == &self.perfil_atual) {
            if let Some((primeiro, _)) = self.perfis.first().cloned() {
                self.registrar(&format!(
                    "O perfil selecionado não existe mais; selecionei \"{primeiro}\"."));
                self.selecionar_perfil(&primeiro);
            }
        }
        let nomes: Vec<String> = finais.iter().map(|(_, nome)| nome.clone()).collect();
        self.registrar(&format!("Importado: {}.", nomes.join(", ")));
        self.enviar_config_trabalhador();
        if gravou {
            Ok(finais.len())
        } else {
            Err("Importei, mas nem tudo ficou guardado no computador. Feche e abra o Modo Foco e confira os perfis.".into())
        }
    }

    // ---- limpar e desinstalar ------------------------------------

    /// Plano exato do limpar, para a tela confirmar a lista e a
    /// execução usar a mesma lista (nada novo entra depois).
    pub fn plano_limpar(&self) -> Vec<PathBuf> {
        plano_limpeza_dados(&self.pasta_dados, Some(&self.pasta_app))
    }

    pub fn plano_desinstalar(&self) -> Vec<PathBuf> {
        let mut atalhos: Vec<PathBuf> = Vec::new();
        if let Some(area) = modo_foco_win::pasta_area_trabalho() {
            atalhos.push(area.join("Modo Foco.lnk"));
        }
        if let Some(fixados) = modo_foco_win::pasta_atalhos_fixados() {
            atalhos.push(fixados.join("Modo Foco.lnk"));
        }
        plano_desinstalacao(&self.pasta_dados, &atalhos, Some(&self.pasta_app))
    }

    pub(crate) fn plano_conferido(&self, plano: &[PathBuf]) -> Vec<PathBuf> {
        // Só entra o que o plano conhecido geraria: arquivo de
        // dados conhecido nas pastas conhecidas, _internal ou
        // atalho conhecido. Lista adulterada não apaga outra coisa.
        let conhecidos: std::collections::HashSet<PathBuf> = self
            .plano_limpar()
            .into_iter()
            .chain(self.plano_desinstalar())
            .collect();
        plano.iter().filter(|p| conhecidos.contains(*p)).cloned().collect()
    }

    pub fn limpar_dados(&mut self, plano_confirmado: &[PathBuf]) -> Result<(), String> {
        if self.foco_ativo || self.transicao_foco {
            return Err("Desative o foco para limpar.".to_string());
        }
        let plano = self.plano_conferido(plano_confirmado);
        if plano.is_empty() {
            return Ok(());
        }
        // Antes de apagar: salvar automático não recria depois,
        // mesmo se a Lixeira apagar só parte.
        self.desinstalado = true;
        if modo_foco_win::enviar_para_lixeira(&plano) {
            self.saiu = true;
            Ok(())
        } else if plano.iter().any(|caminho| !caminho.exists()) {
            self.saiu = true;
            Err("Parte dos dados foi para a Lixeira e parte ficou. Feche e abra o Modo Foco para conferir; não recriei nada por cima.".to_string())
        } else {
            self.desinstalado = false;
            Err("O Windows recusou mandar para a Lixeira; nada foi apagado.".to_string())
        }
    }

    pub fn desinstalar(&mut self, plano_confirmado: &[PathBuf]) -> Result<(), String> {
        if self.foco_ativo || self.transicao_foco {
            return Err("Desative o foco para desinstalar.".to_string());
        }
        let plano = self.plano_conferido(plano_confirmado);
        self.desinstalado = true;
        if !plano.is_empty() && !modo_foco_win::enviar_para_lixeira(&plano) {
            if plano.iter().all(|caminho| caminho.exists()) {
                self.desinstalado = false;
                return Err("O Windows recusou mandar para a Lixeira; nada foi apagado.".to_string());
            }
            self.saiu = true;
            return Err("Parte dos dados foi para a Lixeira e parte ficou. Não recriei nada por cima; apague o resto na mão depois de fechar.".to_string());
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(alvo) = executavel_para_desinstalar(&exe) {
                if !atualizacao::agendar_remocao_executavel(&alvo) {
                    // Parcial não se desfaz pelo salvar automático.
                    self.saiu = true;
                    return Err(
                        "Dados e atalhos foram para a Lixeira, mas não consegui agendar a remoção do ModoFoco.exe; apague ele na mão depois de fechar."
                            .into(),
                    );
                }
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
        if self.transicao_bloqueia("silenciei a atualização") {
            return;
        }
        self.definir_config("atualizacao_silenciada_ate", json!(versao));
    }

    /// Baixa e troca o executável com permissão já dada; fecha o
    /// aplicativo e reabre na versão nova. Perfis intocados.

    /// Encerra de verdade: desativa o foco restaurando tudo
    /// antes, e só sai com a trabalhadora confirmando a
    /// restauração. Falha não finge que saiu limpo.
    pub fn encerrar(&mut self) -> Result<(), String> {
        if self.transicao_foco {
            return Err("Já estou ativando ou desativando o foco; espere terminar.".into());
        }
        if self.foco_ativo {
            self.desativar_foco()?;
        }
        if self.trabalhador_parou_confirmado {
            self.saiu = true;
            return Ok(());
        }
        // Sem foco e sem nada pendente para restaurar, sair não
        // depende da trabalhadora estar viva.
        if pode_sair_sem_trabalhadora(
            self.foco_ativo,
            self.transicao_foco,
            self.prioridades_originais.is_empty(),
        ) {
            self.saiu = true;
            return Ok(());
        }
        // Trabalhadora morta por timeout/pânico anterior: religa
        // para restaurar de verdade antes de sair; se não der,
        // não finge saída limpa.
        if !self.garantir_trabalhador() {
            return Err(
                "Não consegui ligar a vigilância para voltar tudo, então não fechei. Tente sair de novo."
                    .into(),
            );
        }
        if let Some(tx) = &self.trabalhador {
            let (confirmacao_tx, confirmacao_rx) = std::sync::mpsc::sync_channel(1);
            if tx.send(ComandoTrabalhador::Parar(confirmacao_tx)).is_ok() {
                match confirmacao_rx.recv_timeout(Duration::from_secs(5)) {
                    Ok(true) => {
                        self.trabalhador_parou_confirmado = true;
                    }
                    _ => {
                        // Timeout ou não restaurou: a trabalhadora
                        // fica viva (ou religa no próximo tique) e
                        // a próxima ativação tem vigilância.
                        return Err(
                            "Não consegui voltar tudo, então não fechei. Desative o foco e tente sair de novo."
                                .into(),
                        );
                    }
                }
            } else {
                return Err(
                    "A vigilância parou de responder, então não fechei. Tente sair de novo."
                        .into(),
                );
            }
        }
        self.saiu = true;
        Ok(())
    }
}

/// Última ativação importada só com os campos do registro:
/// quando (número), perfil (texto) e fechados (nomes, sem caminho).
pub(crate) fn sanitizar_ultima_ativacao(valor: &Value) -> Option<Value> {
    let obj = valor.as_object()?;
    let quando = obj.get("quando").and_then(|v| v.as_f64())?;
    if !quando.is_finite() || quando < 0.0 {
        return None;
    }
    let perfil = obj.get("perfil").and_then(|v| v.as_str())?;
    let fechados: Vec<String> = obj
        .get("fechados")
        .and_then(|v| v.as_array())
        .map(|itens| {
            itens
                .iter()
                .filter_map(|i| i.as_str())
                .map(|nome| {
                    nome.rsplit(['\\', '/'])
                        .next()
                        .unwrap_or("")
                        .to_string()
                })
                .filter(|nome| !nome.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some(json!({
        "quando": quando,
        "perfil": perfil,
        "fechados": fechados,
    }))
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
        // PowerShell travado não congela a janela para sempre:
        // teto de espera e mata o processo filho.
        let filho = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("MF_LNK", destino)
            .env("MF_ALVO", alvo)
            .env("MF_PASTA", pasta_trabalho)
            .spawn();
        match filho {
            Ok(mut filho) => {
                esperar_filho_com_timeout(&mut filho, Duration::from_secs(10))
                    && destino.exists()
            }
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (destino, alvo, pasta_trabalho);
        false
    }
}

#[cfg(test)]
mod testes_manutencao {
    use super::*;
use modo_foco_core::export_import::montar_exportacao_geral_completa;

    #[test]
    fn importar_aplica_revalidado_normalizado_e_valvula_na_hora() {
        let (mut ponte, base) = ponte_teste("import-normalizado");
        ponte.config = json!({"valvula_escape_ligada": true, "valvula_cpu_propria_percent": 10.0});
        // Geral com vínculo em maiúsculas e válvula desligada:
        // a revalidação normaliza STEAM.EXE e é ela que aplica.
        let geral = montar_exportacao_geral_completa(
            &json!({"valvula_escape_ligada": false}),
            &BTreeMap::new(),
            None,
            None,
            None,
            None,
            Some("https://developer-freitas.github.io/Modo-Foco/catalogo"),
            Some("2.1.0.0"),
            Some("2.1.0.0"),
        );
        let mut geral = geral;
        geral["vinculos_processo"] = json!({"STEAM.EXE": "Jogo"});
        // Prévia destaca a válvula desligando (alerta do core).
        let caminho = base.join("geral.json");
        std::fs::write(
            &caminho,
            serde_json::to_string(&montar_exportacao_perfis(vec![geral.clone()])).unwrap(),
        )
        .unwrap();
        let previa_core = ponte.validar_importacao_arquivo(&caminho).unwrap();
        assert!(
            previa_core.alertas.iter().any(|a| a.contains("desliga a válvula")),
            "{:?}",
            previa_core.alertas
        );
        let previa = ponte.previa_importacao(&previa_core.exportacoes, &previa_core.alertas);
        assert!(
            previa.first().is_some_and(|l| l.starts_with("ATENÇÃO:") && l.contains("válvula")),
            "{previa:?}"
        );
        ponte.aplicar_importacao(&[geral], &[false]).unwrap();
        assert_eq!(
            ponte.vinculos.get("steam.exe").map(|v| v.as_str()),
            Some("Jogo"),
            "normalizado casa: {:?}",
            ponte.vinculos
        );
        assert!(!ponte.valvula_ligada());
        assert!(
            !ponte.valvula.lock().unwrap().ligada,
            "objeto da válvula atualizado na hora, sem esperar trabalhadora"
        );
        assert_eq!(
            ponte.config.get("catalogo_url").and_then(|v| v.as_str()),
            Some("https://developer-freitas.github.io/Modo-Foco/catalogo")
        );
        assert_eq!(
            ponte.config.get("assistente_versao_apresentada").and_then(|v| v.as_str()),
            Some("2.1.0.0")
        );
        assert_eq!(
            ponte.config.get("atualizacao_silenciada_ate").and_then(|v| v.as_str()),
            Some("2.1.0.0")
        );
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn alertas_chegam_na_previa_e_finais_vazio_recusa_sem_aplicar() {
        let (mut ponte, base) = ponte_teste("import-alertas");
        ponte.config = json!({"valvula_escape_ligada": true, "valvula_cpu_propria_percent": 10.0});
        let geral = montar_exportacao_geral_completa(
            &json!({"valvula_escape_ligada": false, "valvula_cpu_propria_percent": 50.0}),
            &BTreeMap::new(), None, None, None, None, None, None, None,
        );
        let prioridade = modo_foco_core::export_import::montar_exportacao_prioridade(
            "Prioridade",
            &BTreeMap::from([("bf4.exe".to_string(), "Tempo real".to_string())]),
            &[],
        );
        let caminho = base.join("alertas.json");
        std::fs::write(
            &caminho,
            serde_json::to_string(&montar_exportacao_perfis(vec![geral, prioridade])).unwrap(),
        )
        .unwrap();
        let previa_core = ponte.validar_importacao_arquivo(&caminho).unwrap();
        assert_eq!(previa_core.alertas.len(), 3, "{:?}", previa_core.alertas);
        let previa = ponte.previa_importacao(&previa_core.exportacoes, &previa_core.alertas);
        // Três alertas em destaque no topo, antes do detalhe.
        assert!(previa[0].starts_with("ATENÇÃO:") && previa[0].contains("válvula"), "{previa:?}");
        assert!(previa[1].contains("50%"), "{previa:?}");
        assert!(previa[2].contains("Tempo real"), "{previa:?}");
        // Listas tortas (substituicoes de outro tamanho): finais
        // vazio vira recusa clara e nada muda.
        let perfis_antes = ponte.perfis.clone();
        let config_antes = ponte.config.clone();
        let erro = ponte
            .aplicar_importacao(&previa_core.exportacoes, &[false])
            .unwrap_err();
        assert!(erro.contains("Nada foi importado"), "{erro}");
        assert_eq!(ponte.perfis, perfis_antes);
        assert_eq!(ponte.config, config_antes);
        assert!(ponte.valvula_ligada(), "válvula não desligou na recusa");
        // Dois backups gerais: recusa igual, nada aplicado.
        let geral2 = previa_core.exportacoes[0].clone();
        let erro = ponte
            .aplicar_importacao(&[geral2.clone(), geral2], &[false, false])
            .unwrap_err();
        assert!(erro.contains("Nada foi importado"), "{erro}");
        assert_eq!(ponte.config, config_antes);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn backup_leva_tudo_e_exportar_no_foco_bloqueia() {
        let (mut ponte, base) = ponte_teste("backup-tudo");
        ponte.config = json!({
            "catalogo_url": "https://developer-freitas.github.io/Modo-Foco/catalogo",
            "assistente_versao_apresentada": "2.0.0.3",
            "atualizacao_silenciada_ate": "2.1.0.0",
            "valvula_escape_ligada": true
        });
        let geral = ponte
            .exportacoes_backup()
            .into_iter()
            .find(|(tipo, _, _)| tipo == "geral")
            .map(|(_, _, valor)| valor)
            .unwrap();
        assert_eq!(
            geral.get("catalogo_url").and_then(|v| v.as_str()),
            Some("https://developer-freitas.github.io/Modo-Foco/catalogo")
        );
        assert_eq!(
            geral.get("assistente_versao_apresentada").and_then(|v| v.as_str()),
            Some("2.0.0.3")
        );
        assert_eq!(
            geral.get("atualizacao_silenciada_ate").and_then(|v| v.as_str()),
            Some("2.1.0.0")
        );
        ponte.foco_ativo = true;
        let caminho = base.join("backup.json");
        assert!(
            ponte
                .exportar_para_arquivo(
                    &[("geral".to_string(), "Configurações e vínculos".to_string())],
                    &caminho,
                    true,
                )
                .is_err(),
            "exportar durante o foco não captura config temporária"
        );
        assert!(!caminho.exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn sair_sem_trabalhadora_e_manter_copias_so_confirmadas() {
        assert!(pode_sair_sem_trabalhadora(false, false, true));
        assert!(!pode_sair_sem_trabalhadora(true, false, true));
        assert!(!pode_sair_sem_trabalhadora(false, false, false));
        let (mut ponte, base) = ponte_teste("sair-sem-trabalhadora");
        // Sem foco, sem pendência, sem trabalhadora: sai.
        ponte.encerrar().unwrap();
        assert!(ponte.saiu);
        // Manter cópias sem lista confirmada não recalcula nem grava.
        let (mut ponte, base2) = ponte_teste("manter-copias");
        std::fs::write(ponte.pasta_app.join("perfis.json"), "{}").unwrap();
        ponte.manter_copias_antigas();
        assert!(
            ponte.config.get("copias_antigas_mantidas").is_none(),
            "sem lista confirmada, nada gravado"
        );
        ponte.copias_confirmadas = Some(vec!["perfis.json".to_string()]);
        ponte.manter_copias_antigas();
        assert!(ponte.config.get("copias_antigas_mantidas").is_some());
        let _ = std::fs::remove_dir_all(base);
        let _ = std::fs::remove_dir_all(base2);
    }

    #[test]
    fn esperar_filho_tem_teto_e_mata() {
        #[cfg(not(windows))]
        {
            let mut filho = std::process::Command::new("sleep")
                .arg("5")
                .spawn()
                .unwrap();
            assert!(
                !esperar_filho_com_timeout(&mut filho, Duration::from_millis(100)),
                "estourou o teto e matou, sem congelar"
            );
            let mut filho = std::process::Command::new("true").spawn().unwrap();
            assert!(esperar_filho_com_timeout(&mut filho, Duration::from_secs(5)));
        }
    }

    #[test]
    fn ultima_ativacao_importada_sanitizada() {
        let limpa = sanitizar_ultima_ativacao(&json!({
            "quando": 123.0,
            "perfil": "Jogo",
            "fechados": ["C:\\Apps\\discord.exe", "steam.exe"],
            "caminho_plantado": "C:\\Windows\\System32\\cmd.exe"
        }))
        .unwrap();
        assert_eq!(limpa["fechados"], json!(["discord.exe", "steam.exe"]));
        assert!(limpa.get("caminho_plantado").is_none());
        assert!(sanitizar_ultima_ativacao(&json!({"quando": "ontem"})).is_none());
        assert!(sanitizar_ultima_ativacao(&json!({"quando": -1.0, "perfil": "Jogo"})).is_none());
    }
}


/// Linhas da prévia do backup geral: o que muda nas
/// configurações atuais, com desligar o limitador em destaque
/// (válvula vem nos alertas do core, no topo da prévia).
pub(crate) fn linhas_previa_geral(config_atual: &Value, geral: &Value) -> Vec<String> {
    let mut linhas: Vec<String> = Vec::new();
    let ajustes = geral.get("ajustes");
    let bool_ajuste = |chave: &str| ajustes.and_then(|a| a.get(chave)).and_then(|v| v.as_bool());
    // Válvula desligando vem nos alertas do core, em destaque
    // no topo da prévia; aqui fica o limitador, que o core não
    // alerta.
    let limitador_atual = config_atual
        .get("limitador_cpu_ligado")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    if limitador_atual && bool_ajuste("limitador_cpu_ligado") == Some(false) {
        linhas.push("ATENÇÃO: este backup desliga o limitador de CPU.".to_string());
    }
    linhas.push(
        "Configurações e vínculos atuais são substituídos pelos do backup.".to_string(),
    );
    if let Some(ajustes) = ajustes {
        linhas.extend(super::perfis_extras::linhas_ajustes_cpu(ajustes));
        linhas.extend(super::perfis_extras::linhas_ajustes_configuracao(ajustes));
    }
    if let Some(url) = geral.get("catalogo_url").and_then(|v| v.as_str()) {
        if !url.is_empty() {
            linhas.push(format!("URL do catálogo do backup: {url}"));
        }
    }
    linhas
}

/// Sair sem trabalhadora só quando não há nada para restaurar:
/// sem foco, sem transição e sem prioridade original pendente.
pub(crate) fn pode_sair_sem_trabalhadora(
    foco_ativo: bool,
    transicao_foco: bool,
    sem_originais_pendentes: bool,
) -> bool {
    !foco_ativo && !transicao_foco && sem_originais_pendentes
}

/// Espera processo filho com teto: estourou, mata e espera o
/// filho sair (sem zumbi nem janela congelada para sempre).
pub(crate) fn esperar_filho_com_timeout(
    filho: &mut std::process::Child,
    limite: Duration,
) -> bool {
    let inicio = std::time::Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if inicio.elapsed() >= limite {
                    let _ = filho.kill();
                    let _ = filho.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return false,
        }
    }
}
