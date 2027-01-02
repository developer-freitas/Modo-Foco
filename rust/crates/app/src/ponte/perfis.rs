//! Perfis de foco e de prioridade, marcações e vínculos de processo.

use super::*;

pub(crate) fn perfis_de_valor(valor: &Value) -> PerfisFoco {
    let mut perfis: PerfisFoco = Vec::new();
    if let Some(objeto) = valor.as_object() {
        for (nome, aplicativos) in objeto {
            let lista: Vec<String> = aplicativos
                .as_array()
                .map(|itens| {
                    itens
                        .iter()
                        .filter_map(|i| i.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            perfis.push((nome.clone(), lista));
        }
    }
    perfis
}

pub(crate) fn perfis_para_valor(perfis: &PerfisFoco) -> Value {
    let mut objeto = Map::new();
    for (nome, aplicativos) in perfis {
        objeto.insert(nome.clone(), json!(aplicativos));
    }
    Value::Object(objeto)
}


/// Nome de perfil/pasta: sem vazio, sem controle nem caractere
/// de direção que disfarça o nome na tela.
pub(crate) fn nome_valido(nome: &str) -> bool {
    let nome = nome.trim();
    !nome.is_empty()
        && !nome.chars().any(|c| {
            c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')
        })
}

impl EstadoPonte {
    pub fn nomes_perfis(&self) -> Vec<String> {
        self.perfis.iter().map(|(n, _)| n.clone()).collect()
    }

    pub fn aplicativos_do_perfil(&self, nome: &str) -> Vec<String> {
        self.perfis
            .iter()
            .find(|(n, _)| n == nome)
            .map(|(_, apps)| apps.clone())
            .unwrap_or_default()
    }

    /// Troca o perfil selecionado e recarrega as marcações dele.
    pub fn selecionar_perfil(&mut self, nome: &str) {
        if self.transicao_bloqueia("troquei de perfil") {
            return;
        }
        if !self.perfis.iter().any(|(n, _)| n == nome) {
            return;
        }
        if self.perfil_atual != nome && !self.foco_ativo {
            // Marcação manual expira ao trocar de perfil fora do
            // foco; durante o foco, trocar não apaga a sessão.
            self.fechar_manual.clear();
            self.fechar_manual_pendentes.clear();
        }
        self.perfil_atual = nome.to_string();
        self.marcados = self
            .aplicativos_do_perfil(nome)
            .into_iter()
            .map(|a| a.to_lowercase())
            .collect();
        self.definir_config("perfil_foco_selecionado", json!(nome));
    }

    /// Salva as marcações atuais no perfil (só aplicativo conhecido,
    /// sem WebView2: ela vai junto do dono, nunca para o arquivo).
    /// Salvar automático: marcação concluída grava na hora, no
    /// mesmo nome, sem clicar em salvar. O botão antigo saiu da
    /// tela; esta função fica como redundância declarada.
    pub fn salvar_perfil_atual(&mut self) {
        if self.transicao_bloqueia("salvei o perfil") {
            return;
        }
        self.salvar_perfil_atual_silencioso();
        self.registrar(&format!("Perfil \"{}\" salvo.", self.perfil_atual));
    }

    pub(crate) fn salvar_perfil_atual_silencioso(&mut self) {
        let conhecidos = aplicativos_conhecidos_perfil();
        let mut aplicativos: Vec<String> = self
            .marcados
            .iter()
            .filter(|m| conhecidos.contains(*m))
            .cloned()
            .collect();
        aplicativos.sort();
        if let Some((_, lista)) = self
            .perfis
            .iter_mut()
            .find(|(n, _)| *n == self.perfil_atual)
        {
            *lista = aplicativos;
        }
        self.salvar_perfis();
    }

    pub fn novo_perfil(&mut self, nome: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let nome = nome.trim();
        if !nome_valido(nome) {
            return Err("Dê um nome ao perfil, sem caractere escondido.".to_string());
        }
        if self.perfis.iter().any(|(n, _)| n == nome) {
            return Err("Já existe um perfil com esse nome.".to_string());
        }
        let copia = self.aplicativos_do_perfil(&self.perfil_atual.clone());
        self.perfis.push((nome.to_string(), copia));
        self.salvar_perfis();
        self.selecionar_perfil(nome);
        Ok(())
    }

    /// Duplica o perfil atual: cópia das marcações atuais (incluindo
    /// ajuste ainda não salvo), da pasta e das ligações, com nome
    /// "<nome> (1)", a segunda "(2)", como no Explorador. O original
    /// não é tocado; a cópia já entra selecionada e editável.
    pub fn duplicar_perfil_atual(&mut self) -> String {
        if self.transicao_bloqueia("dupliquei o perfil") {
            return String::new();
        }
        if !self.perfis.iter().any(|(n, _)| n == &self.perfil_atual) {
            self.registrar("O perfil selecionado não existe mais; nada foi duplicado.");
            return String::new();
        }
        let original = self.perfil_atual.clone();
        let conhecidos = aplicativos_conhecidos_perfil();
        let mut aplicativos: Vec<String> = self.marcados.iter()
            .filter(|m| conhecidos.contains(*m)).cloned().collect();
        aplicativos.sort();
        // Salva as marcações atuais no original só para a cópia sair
        // igual ao que está na tela; depois volta o original ao que era.
        let antes = self.aplicativos_do_perfil(&original);
        if let Some((_, lista)) = self.perfis.iter_mut().find(|(n, _)| *n == original) {
            *lista = aplicativos;
        }
        let nome = self.duplicar_perfil("foco", &original).unwrap_or_default();
        if let Some((_, lista)) = self.perfis.iter_mut().find(|(n, _)| *n == original) {
            *lista = antes;
        }
        self.salvar_perfis();
        if !nome.is_empty() {
            self.selecionar_perfil(&nome);
        }
        nome
    }

    pub fn excluir_perfil_atual(&mut self) -> Result<(), String> {
        let nome = self.perfil_atual.clone();
        self.excluir_perfil(&nome)
    }

    /// Exclui um perfil de foco sem resíduo: pasta, ligações de
    /// prioridade/CPU/configuração e vínculos saem junto, para
    /// recriar com o mesmo nome não herdar nada.
    pub fn excluir_perfil(&mut self, nome: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        if self.perfis.len() <= 1 {
            return Err("Precisa sobrar pelo menos um perfil.".to_string());
        }
        if self.foco_ativo && self.perfil_em_uso == nome {
            return Err("Desative o foco para excluir o perfil em uso.".into());
        }
        if !self.perfis.iter().any(|(n, _)| n == nome) {
            return Err("Esse perfil não existe mais.".into());
        }
        self.perfis.retain(|(n, _)| n != nome);
        self.vinculos.retain(|_, perfil| perfil != nome);
        if let Some(links) = self.dados_prioridade.get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            links.remove(nome);
        }
        if let Some(grupos) = self.config.get_mut("grupos_perfis_foco")
            .and_then(|v| v.as_object_mut())
        {
            for membros in grupos.values_mut() {
                if let Some(lista) = membros.as_array_mut() {
                    lista.retain(|v| v.as_str() != Some(nome));
                }
            }
            grupos.retain(|_, m| m.as_array().map(|a| !a.is_empty()).unwrap_or(false));
        }
        for chave in ["ligacoes_cpu", "ligacoes_configuracao"] {
            if let Some(ligacoes) = self.config.get_mut(chave)
                .and_then(|v| v.as_object_mut())
            {
                ligacoes.remove(nome);
            }
        }
        self.salvar_prioridades();
        self.salvar_vinculos();
        self.salvar_config();
        self.salvar_perfis();
        if self.perfil_atual == nome {
            let primeiro = self.perfis[0].0.clone();
            self.selecionar_perfil(&primeiro);
        }
        self.enviar_config_trabalhador();
        self.registrar(&format!("Perfil \"{nome}\" excluído."));
        Ok(())
    }

    // ---- lista de aplicativos ------------------------------------

    pub(crate) fn linhas_de_grupos(&self, grupos: &[Grupo]) -> Vec<LinhaAplicativo> {
        let travados = ajudantes_travados(grupos, &self.marcados);
        grupos
            .iter()
            .map(|g| LinhaAplicativo {
                nome: g.name.clone(),
                lower: g.lower.clone(),
                memoria_mb: g.memory as f64 / (1024.0 * 1024.0),
                marcado: self.marcados.contains(&g.lower),
                travado: travados.contains(&g.lower) && !self.marcados.contains(&g.lower),
                filhos: linhas_filhos(g, grupos),
                editora: if g.path.is_empty() {
                    String::new()
                } else {
                    modo_foco_win::editora_de(&g.path)
                },
                janela: g.has_window,
                webview: g.is_webview,
                orfa: g.is_webview && g.orphan,
                partes: g.pids.len(),
                prateleira: 0,
                selo: String::new(),
                caminho: g.path.clone(),
            })
            .collect()
    }

    /// Marca/desmarca um aplicativo e quem vai junto com ele
    /// (dependências, ajudantes e WebView2 do dono, sem cadeia).
    pub fn alternar_marcacao(&mut self, lower: &str, marcar: bool) {
        if self.transicao_bloqueia("mudei a marcação") {
            return;
        }
        // Identificado ao vivo: marcação é "fechar no foco", manual,
        // com a família junto. Nunca entra em perfil.
        if !modo_foco_core::catalog::is_closeable_name(lower)
            && !lower.starts_with("webview2:")
        {
            let (processos, _, meu_pid, pai_pid, pai_identidade) = foto_processos();
            let identificados = super::catalogo::grupos_identificados(
                &processos, meu_pid, pai_pid, pai_identidade.as_ref(), &self.pasta_dados, &self.pasta_app,
            );
            let mut conjunto: BTreeSet<String> = [lower.to_string()].into_iter().collect();
            if let Some(grupo) = identificados.iter().find(|g| g.lower == lower) {
                conjunto.extend(grupo.familia.iter().cloned());
            }
            if marcar {
                if self.foco_ativo {
                    // Desconhecido marcado durante o foco pede
                    // caixinha: pendente, não fecha até confirmar.
                    let novos: Vec<String> = conjunto
                        .iter()
                        .filter(|item| !self.fechar_manual.contains(*item))
                        .cloned()
                        .collect();
                    self.fechar_manual_pendentes.extend(novos);
                    self.registrar(&format!(
                        "{lower} marcado durante o foco: só fecha depois da confirmação dos desconhecidos."
                    ));
                } else {
                    self.fechar_manual.extend(conjunto);
                }
            } else {
                for item in &conjunto {
                    self.fechar_manual.remove(item);
                    self.fechar_manual_pendentes.remove(item);
                    if self.foco_ativo {
                        // Desmarcar durante o foco protege na hora.
                        self.protegidos_sessao.insert(item.clone());
                        self.permitidos_sessao.insert(item.clone());
                    }
                }
                if self.foco_ativo {
                    self.persistir_sessao_estado();
                    self.enviar_config_trabalhador();
                }
            }
            return;
        }
        let (processos, janelas, meu_pid, pai_pid, pai_identidade) = foto_processos();
        let grupos = group_apps_com_pai(&processos, &janelas, meu_pid, pai_pid, pai_identidade.as_ref());
        let mut conjunto: BTreeSet<String> = BTreeSet::new();
        conjunto.insert(lower.to_string());
        for outro in grupos_que_vao_junto(lower, &grupos) {
            conjunto.insert(outro.lower);
        }
        for dep in with_dependencies([lower]) {
            conjunto.insert(dep);
        }
        if marcar {
            self.marcados.extend(conjunto.iter().cloned());
            if self.foco_ativo {
                // Permitir durante o foco protege na sessão.
                for item in &conjunto {
                    self.protegidos_sessao.insert(item.clone());
                    self.permitidos_sessao.insert(item.clone());
                    self.fechar_manual.remove(item);
                }
                self.persistir_sessao_estado();
                self.enviar_config_trabalhador();
            }
        } else {
            for item in &conjunto {
                self.marcados.remove(item);
            }
            if self.foco_ativo {
                // Desmarcar conhecido durante o foco protege na
                // sessão, igual ao identificado: a vigilância não
                // fecha nesta ativação. O perfil salvo já perdeu a
                // marcação, então na próxima ativação ele fecha
                // como qualquer fora do perfil.
                for item in &conjunto {
                    self.protegidos_sessao.insert(item.clone());
                    self.permitidos_sessao.insert(item.clone());
                    self.fechar_manual.remove(item);
                }
                self.persistir_sessao_estado();
                self.enviar_config_trabalhador();
                self.registrar(&format!(
                    "{lower} desmarcado durante o foco: protegido nesta sessão; na próxima ativação vale o perfil salvo."
                ));
            }
        }
        // Salvar automático na hora, mesmo nome.
        self.salvar_perfil_atual_silencioso();
    }

    pub fn ram_status(&self) -> Option<modo_foco_win::RamStatus> {
        modo_foco_win::ram_status()
    }

    pub fn nucleos_fisicos(&self) -> u32 {
        modo_foco_win::nucleos_fisicos()
            .or_else(modo_foco_win::nucleos_logicos)
            .unwrap_or(1)
            .max(1)
    }


    // ---- vínculos de processo ------------------------------------

    pub(crate) fn salvar_vinculos(&mut self) -> bool {
        let objeto: Map<String, Value> = self
            .vinculos
            .iter()
            .map(|(exe, perfil)| (exe.clone(), json!(perfil)))
            .collect();
        self.definir_config("vinculos_processo", Value::Object(objeto))
    }

    /// Vincula um aplicativo ao perfil. Nome identificado ao
    /// vivo ("Assetto Corsa") resolve para o executável filho
    /// (acs.exe). Vínculo existente para outro perfil não é
    /// sobrescrito em silêncio: pede confirmação de quem chama.
    pub fn vincular(
        &mut self,
        texto: &str,
        perfil: &str,
        sobrescrever: bool,
    ) -> Result<String, String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        if !self.perfis.iter().any(|(n, _)| n == perfil) {
            return Err("Escolha um perfil que existe.".to_string());
        }
        let (processos, _, meu_pid, pai_pid, pai_identidade) = foto_processos();
        let identificados: Vec<(String, String)> =
            super::catalogo::grupos_identificados(
                &processos, meu_pid, pai_pid, pai_identidade.as_ref(), &self.pasta_dados, &self.pasta_app)
                .into_iter()
                .map(|g| (g.nome_exibicao, g.lower))
                .collect();
        let exe = modo_foco_core::vinculos::exe_de_nome_vinculo(texto, &identificados)
            .ok_or_else(|| "Escreva o nome do aplicativo, tipo jogo.exe.".to_string())?;
        if modo_foco_core::catalog::nao_fecha(&exe)
            || modo_foco_core::catalog::is_nao_oferecer(&exe)
            || exe == "modofoco.exe"
        {
            return Err(format!("{exe} é parte do Windows ou do próprio Modo Foco e não pode ser vinculado."));
        }
        if let Some(atual) = self.vinculos.get(&exe) {
            if atual != perfil && !sobrescrever {
                return Err(format!(
                    "{exe} já está vinculado ao perfil \"{atual}\"."));
            }
        }
        self.vinculos.insert(exe.clone(), perfil.to_string());
        self.salvar_vinculos();
        self.enviar_config_trabalhador();
        self.registrar(&format!("{exe} vinculado ao perfil \"{perfil}\"."));
        Ok(exe)
    }

    pub fn remover_vinculo(&mut self, exe: &str) {
        if self.transicao_bloqueia("removi o vínculo") {
            return;
        }
        if self.vinculos.remove(exe).is_some() {
            self.salvar_vinculos();
            self.registrar(&format!("Vínculo de {exe} removido."));
        }
    }

    // ---- prioridade ----------------------------------------------

    pub fn nomes_prioridade(&self) -> Vec<String> {
        self.dados_prioridade
            .get("profiles")
            .and_then(|v| v.as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn prioridade_selecionada(&self) -> String {
        self.dados_prioridade
            .get("selected")
            .and_then(|v| v.as_str())
            .unwrap_or("Padrao")
            .to_string()
    }

    pub fn selecionar_prioridade(&mut self, nome: &str) {
        if self.transicao_bloqueia("troquei o perfil de prioridade") {
            return;
        }
        if !self.nomes_prioridade().iter().any(|n| n == nome) {
            return;
        }
        if let Some(objeto) = self.dados_prioridade.as_object_mut() {
            objeto.insert("selected".to_string(), json!(nome));
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
    }

    /// Níveis salvos do perfil de prioridade selecionado.
    pub fn niveis_prioridade(&self) -> BTreeMap<String, String> {
        let selecionada = self.prioridade_selecionada();
        self.dados_prioridade
            .get("profiles")
            .and_then(|p| p.get(&selecionada))
            .and_then(|v| v.as_object())
            .map(|o| {
                o.iter()
                    .filter_map(|(exe, nivel)| {
                        nivel.as_str().map(|n| (exe.clone(), n.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Salva os níveis marcados, preservando aplicativo fechado que
    /// não aparece na lista (desmarcar só tira quem está visível).
    pub fn salvar_prioridade(&mut self, marcados: &BTreeMap<String, String>, visiveis: &BTreeSet<String>) {
        if self.transicao_bloqueia("salvei a prioridade") {
            return;
        }
        let selecionada = self.prioridade_selecionada();
        let mut niveis = self.niveis_prioridade();
        for exe in visiveis {
            niveis.remove(exe);
        }
        for (exe, nivel) in marcados {
            if priority_level(nivel).is_some() {
                niveis.insert(exe.clone(), nivel.clone());
            }
        }
        if let Some(perfis) = self
            .dados_prioridade
            .get_mut("profiles")
            .and_then(|v| v.as_object_mut())
        {
            let objeto: Map<String, Value> = niveis
                .into_iter()
                .map(|(exe, nivel)| (exe, json!(nivel)))
                .collect();
            perfis.insert(selecionada, Value::Object(objeto));
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
    }

    pub fn novo_perfil_prioridade(&mut self, nome: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let nome = nome.trim();
        if !nome_valido(nome) {
            return Err("Dê um nome ao perfil, sem caractere escondido.".to_string());
        }
        if self.nomes_prioridade().iter().any(|n| n == nome) {
            return Err("Já existe um perfil com esse nome.".to_string());
        }
        if let Some(perfis) = self
            .dados_prioridade
            .get_mut("profiles")
            .and_then(|v| v.as_object_mut())
        {
            perfis.insert(nome.to_string(), json!({}));
        }
        self.selecionar_prioridade(nome);
        Ok(())
    }

    pub fn excluir_prioridade_selecionada(&mut self) -> Result<(), String> {
        let selecionada = self.prioridade_selecionada();
        self.excluir_prioridade(&selecionada)
    }

    pub fn excluir_prioridade(&mut self, selecionada: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let nomes = self.nomes_prioridade();
        if nomes.len() <= 1 {
            return Err("Precisa sobrar pelo menos um perfil.".to_string());
        }
        if !nomes.iter().any(|n| n == selecionada) {
            return Err("Esse perfil de prioridade não existe mais.".into());
        }
        let selecionada = selecionada.to_string();
        if let Some(perfis) = self
            .dados_prioridade
            .get_mut("profiles")
            .and_then(|v| v.as_object_mut())
        {
            perfis.remove(&selecionada);
        }
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            for lista in links.values_mut() {
                if let Some(itens) = lista.as_array_mut() {
                    itens.retain(|i| i.as_str() != Some(selecionada.as_str()));
                }
            }
        }
        let primeira = self.nomes_prioridade().into_iter().next().unwrap_or_default();
        self.selecionar_prioridade(&primeira);
        self.registrar(&format!("Perfil de prioridade \"{selecionada}\" excluído."));
        Ok(())
    }

    /// Perfis de foco ligados ao perfil de prioridade selecionado.
    pub fn ligacoes_prioridade(&self) -> Vec<String> {
        let selecionada = self.prioridade_selecionada();
        let mut ligados: Vec<String> = Vec::new();
        if let Some(links) = self
            .dados_prioridade
            .get("links")
            .and_then(|v| v.as_object())
        {
            for (foco, lista) in links {
                let tem = lista
                    .as_array()
                    .map(|itens| itens.iter().any(|i| i.as_str() == Some(selecionada.as_str())))
                    .unwrap_or(false);
                if tem {
                    ligados.push(foco.clone());
                }
            }
        }
        ligados
    }

    pub fn alternar_ligacao_prioridade(&mut self, perfil_foco: &str, ligar: bool) {
        let selecionada = self.prioridade_selecionada();
        let _ = self.ligar_prioridade_ao_foco(perfil_foco, &selecionada, ligar);
    }

    /// Liga/desliga um perfil de prioridade nomeado a um perfil de
    /// foco (aba Conexões; mesmo arquivo e formato de sempre).
    pub fn ligar_prioridade_ao_foco(
        &mut self,
        perfil_foco: &str,
        prioridade: &str,
        ligar: bool,
    ) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        if !self.perfis.iter().any(|(n, _)| n == perfil_foco) {
            return Err("Esse perfil de foco não existe mais.".into());
        }
        if ligar && !self.nomes_prioridade().iter().any(|n| n == prioridade) {
            return Err("Esse perfil de prioridade não existe mais.".into());
        }
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            let lista = links
                .entry(perfil_foco.to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = lista.as_array_mut() {
                itens.retain(|i| i.as_str() != Some(prioridade));
                if ligar {
                    itens.push(json!(prioridade));
                }
            }
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
        Ok(())
    }

    /// Aplica agora os níveis marcados nos aplicativos rodando
    /// (botão manual; sem foco também funciona).
    /// Devolve (partes aplicadas, partes recusadas pelo Windows) para a
    /// mensagem da tela, igual ao Python.
    pub fn aplicar_prioridade_agora(&mut self, marcados: &BTreeMap<String, String>) -> (usize, usize) {
        if self.transicao_bloqueia("apliquei a prioridade") {
            return (0, 0);
        }
        let Some((processos, _, _, _, _)) = foto_processos_valida() else {
            self.registrar("Prioridade não aplicada: não consegui ler os processos agora.");
            return (0, 0);
        };
        let mut aplicados = 0usize;
        let mut recusados = 0usize;
        // Mesma resolução da lista: executável comum (identificado
        // ao vivo inclusive) e grupo WebView2 por dono, essencial
        // por sinais excluído e identidade revalidada na ação.
        for (identidade, nivel) in modo_foco_core::prateleiras::pids_prioridade(&processos, marcados) {
            if let Some(classe) = priority_level(&nivel) {
                if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                    // Manual durante o foco guarda o original para
                    // desativar devolver; original ilegível não
                    // aplica, senão não há o que devolver.
                    if self.foco_ativo
                        && !self.prioridades_originais.contains_key(&identidade.chave())
                    {
                        match modo_foco_win::prioridade_processo_atual(identidade.pid) {
                            Some(original) => {
                                registrar_original_manual(
                                    &mut self.prioridades_originais,
                                    &identidade,
                                    Some(original),
                                );
                            }
                            None => {
                                recusados += 1;
                                continue;
                            }
                        }
                    }
                    if modo_foco_win::definir_prioridade_processo_identidade(
                        identidade.pid,
                        prioridade,
                        &identidade.lower,
                        &identidade.path,
                        identidade.criado_em,
                    ) {
                        aplicados += 1;
                    } else {
                        recusados += 1;
                    }
                }
            }
        }
        if self.foco_ativo && aplicados > 0 {
            self.persistir_sessao_estado();
            self.enviar_config_trabalhador();
        }
        self.registrar(&format!(
            "Prioridade aplicada em {}.",
            plural(aplicados, "parte", "partes")
        ));
        (aplicados, recusados)
    }

    // ---- limitador, fundo e válvula (configurações) --------------
}


/// Guarda o original de prioridade manual sem sobrescrever o
/// original da ativação: o primeiro original é o que desativar
/// devolve. `false` = sem original legível, não aplicar.
pub(crate) fn registrar_original_manual(
    originais: &mut BTreeMap<String, (modo_foco_core::types::IdentidadeProcesso, String)>,
    identidade: &modo_foco_core::types::IdentidadeProcesso,
    original: Option<PrioridadeProcesso>,
) -> bool {
    if originais.contains_key(&identidade.chave()) {
        return true;
    }
    match original {
        Some(nivel) => {
            originais.insert(
                identidade.chave(),
                (
                    identidade.clone(),
                    super::foco::nome_nivel_prioridade(nivel).to_string(),
                ),
            );
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod testes_perfis {
    use super::*;

    #[test]
    fn desmarcar_conhecido_no_foco_protege_na_sessao_e_persiste() {
        let (mut ponte, base) = crate::ponte::ponte_teste("desmarcar-conhecido");
        ponte.foco_ativo = true;
        ponte.marcados.insert("chrome.exe".to_string());
        std::fs::write(
            ponte.pasta_dados.join("estado.json"),
            "{\"closed_paths\":[]}",
        )
        .unwrap();
        ponte.alternar_marcacao("chrome.exe", false);
        assert!(!ponte.marcados.contains("chrome.exe"), "perfil salvo perdeu a marcação");
        assert!(ponte.protegidos_sessao.contains("chrome.exe"), "sessão protege");
        assert!(ponte.permitidos_sessao.contains("chrome.exe"));
        assert!(
            ponte.registro.iter().any(|r| r.contains("protegido nesta sessão")),
            "comportamento declarado: {:?}",
            ponte.registro
        );
        let estado = std::fs::read_to_string(ponte.pasta_dados.join("estado.json")).unwrap();
        assert!(estado.contains("chrome.exe"), "persistiu: {estado}");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn original_manual_nao_sobrescreve_o_da_ativacao() {
        let identidade = modo_foco_core::types::IdentidadeProcesso {
            pid: 42,
            lower: "bf4.exe".to_string(),
            path: "C:\\Apps\\bf4.exe".to_string(),
            criado_em: Some(100),
        };
        let mut originais = BTreeMap::new();
        assert!(!registrar_original_manual(&mut originais, &identidade, None));
        assert!(originais.is_empty(), "ilegível não guarda nem aplica");
        assert!(registrar_original_manual(
            &mut originais,
            &identidade,
            Some(PrioridadeProcesso::Normal)
        ));
        assert!(registrar_original_manual(
            &mut originais,
            &identidade,
            Some(PrioridadeProcesso::Alta)
        ));
        assert_eq!(originais[&identidade.chave()].1, "Normal");
    }
}
