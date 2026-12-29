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
        if !self.perfis.iter().any(|(n, _)| n == nome) {
            return;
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
    pub fn salvar_perfil_atual(&mut self) {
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
        self.registrar(&format!("Perfil \"{}\" salvo.", self.perfil_atual));
    }

    pub fn novo_perfil(&mut self, nome: &str) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() {
            return Err("Dê um nome ao perfil.".to_string());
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

    pub fn excluir_perfil_atual(&mut self) -> Result<(), String> {
        if self.perfis.len() <= 1 {
            return Err("Precisa sobrar pelo menos um perfil.".to_string());
        }
        let nome = self.perfil_atual.clone();
        self.perfis.retain(|(n, _)| *n != nome);
        self.vinculos.retain(|_, perfil| *perfil != nome);
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            links.remove(&nome);
        }
        self.salvar_prioridades();
        self.salvar_vinculos();
        self.salvar_perfis();
        let primeiro = self.perfis[0].0.clone();
        self.selecionar_perfil(&primeiro);
        self.registrar(&format!("Perfil \"{nome}\" excluído."));
        Ok(())
    }

    // ---- lista de aplicativos ------------------------------------

    /// Grupos conhecidos rodando agora, com marcação e travamento.
    #[allow(dead_code)]
    pub fn listar_aplicativos(&self) -> Vec<LinhaAplicativo> {
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        self.linhas_de_grupos(&grupos)
    }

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
            })
            .collect()
    }

    /// Marca/desmarca um aplicativo e quem vai junto com ele
    /// (dependências, ajudantes e WebView2 do dono, sem cadeia).
    pub fn alternar_marcacao(&mut self, lower: &str, marcar: bool) {
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let mut conjunto: BTreeSet<String> = BTreeSet::new();
        conjunto.insert(lower.to_string());
        for outro in grupos_que_vao_junto(lower, &grupos) {
            conjunto.insert(outro.lower);
        }
        for dep in with_dependencies([lower]) {
            conjunto.insert(dep);
        }
        if marcar {
            self.marcados.extend(conjunto);
        } else {
            for item in conjunto {
                self.marcados.remove(&item);
            }
        }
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

    pub(crate) fn salvar_vinculos(&mut self) {
        let objeto: Map<String, Value> = self
            .vinculos
            .iter()
            .map(|(exe, perfil)| (exe.clone(), json!(perfil)))
            .collect();
        self.definir_config("vinculos_processo", Value::Object(objeto));
    }

    /// Vincula um aplicativo (nome com ou sem .exe, caminho é reduzido
    /// ao nome) ao perfil escolhido.
    pub fn vincular(&mut self, texto: &str, perfil: &str) -> Result<String, String> {
        let base = texto
            .trim()
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if base.is_empty() {
            return Err("Escreva o nome do aplicativo, tipo jogo.exe.".to_string());
        }
        let exe = if base.ends_with(".exe") {
            base
        } else {
            format!("{base}.exe")
        };
        if !self.perfis.iter().any(|(n, _)| n == perfil) {
            return Err("Escolha um perfil que existe.".to_string());
        }
        self.vinculos.insert(exe.clone(), perfil.to_string());
        self.salvar_vinculos();
        self.registrar(&format!("{exe} vinculado ao perfil \"{perfil}\"."));
        Ok(exe)
    }

    pub fn remover_vinculo(&mut self, exe: &str) {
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
        self.registrar("Perfil de prioridade salvo.");
    }

    pub fn novo_perfil_prioridade(&mut self, nome: &str) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() {
            return Err("Dê um nome ao perfil.".to_string());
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
        let nomes = self.nomes_prioridade();
        if nomes.len() <= 1 {
            return Err("Precisa sobrar pelo menos um perfil.".to_string());
        }
        let selecionada = self.prioridade_selecionada();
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
        if let Some(links) = self
            .dados_prioridade
            .get_mut("links")
            .and_then(|v| v.as_object_mut())
        {
            let lista = links
                .entry(perfil_foco.to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = lista.as_array_mut() {
                itens.retain(|i| i.as_str() != Some(selecionada.as_str()));
                if ligar {
                    itens.push(json!(selecionada));
                }
            }
        }
        self.salvar_prioridades();
        self.enviar_config_trabalhador();
    }

    /// Aplica agora os níveis marcados nos aplicativos rodando
    /// (botão manual; sem foco também funciona).
    /// Devolve (partes aplicadas, partes recusadas pelo Windows) para a
    /// mensagem da tela, igual ao Python.
    pub fn aplicar_prioridade_agora(&mut self, marcados: &BTreeMap<String, String>) -> (usize, usize) {
        let (processos, _, _, _) = foto_processos();
        let mut aplicados = 0usize;
        let mut recusados = 0usize;
        for processo in &processos {
            if let Some(nivel) = marcados.get(&processo.lower) {
                if let Some(classe) = priority_level(nivel) {
                    if let Some(prioridade) = PrioridadeProcesso::de_valor(classe) {
                        if modo_foco_win::definir_prioridade_processo(processo.pid, prioridade) {
                            aplicados += 1;
                        } else {
                            recusados += 1;
                        }
                    }
                }
            }
        }
        self.registrar(&format!(
            "Prioridade aplicada em {aplicados} processo(s)."
        ));
        (aplicados, recusados)
    }

    // ---- limitador, fundo e válvula (configurações) --------------
}
