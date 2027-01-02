//! Perfis de CPU e de configuração do app, grupos (pastas) de perfis
//! de foco e ligações foco↔CPU/configuração.
//!
//! Tudo mora em `configuracoes.json`, em chaves próprias:
//! `perfis_cpu`, `perfis_configuracao` (nome -> pacote fechado de
//! ajustes), `grupos_perfis_foco` (pasta -> perfis de foco),
//! `ligacoes_cpu` e `ligacoes_configuracao` (perfil de foco -> perfil
//! ligado). Sem ligação, o comportamento é o de sempre: nada muda.

use super::*;
use modo_foco_core::export_import::{nome_disponivel, AJUSTES_CONFIGURACAO, AJUSTES_CPU};

pub(crate) const CHAVES_EXTRAS: [&str; 5] = [
    "perfis_cpu",
    "perfis_configuracao",
    "grupos_perfis_foco",
    "ligacoes_cpu",
    "ligacoes_configuracao",
];

fn objeto<'a>(config: &'a Value, chave: &str) -> Option<&'a Map<String, Value>> {
    config.get(chave).and_then(|v| v.as_object())
}

impl EstadoPonte {
    /// O pedaço de `config` com grupos e ligações (para importar).
    pub fn extras_perfis(&self) -> Value {
        let mut extras = Map::new();
        for chave in CHAVES_EXTRAS {
            extras.insert(
                chave.to_string(),
                self.config.get(chave).cloned().unwrap_or_else(|| json!({})),
            );
        }
        Value::Object(extras)
    }

    pub fn aplicar_extras_perfis(&mut self, extras: &Value) -> bool {
        if self.transicao_foco {
            return false;
        }
        if let Some(obj) = self.config.as_object_mut() {
            for chave in CHAVES_EXTRAS {
                if let Some(v) = extras.get(chave) {
                    obj.insert(chave.to_string(), v.clone());
                }
            }
        }
        let ok = self.salvar_config();
        self.enviar_config_trabalhador();
        ok
    }

    fn gravar_extras(&mut self) {
        self.salvar_config();
        self.enviar_config_trabalhador();
    }

    // ---- grupos (pastas) de perfis de foco ------------------------

    /// Pastas com os perfis que existem; perfil em duas pastas fica
    /// só na primeira, pasta vazia some da tela.
    pub fn grupos_perfis(&self) -> Vec<(String, Vec<String>)> {
        let existentes: BTreeSet<&str> = self.perfis.iter().map(|(n, _)| n.as_str()).collect();
        let mut vistos: BTreeSet<String> = BTreeSet::new();
        let mut grupos = Vec::new();
        if let Some(obj) = objeto(&self.config, "grupos_perfis_foco") {
            for (pasta, membros) in obj {
                let lista: Vec<String> = membros
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .filter(|n| existentes.contains(n.as_str()) && vistos.insert(n.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                if !lista.is_empty() {
                    grupos.push((pasta.clone(), lista));
                }
            }
        }
        grupos
    }

    pub fn pasta_do_perfil(&self, nome: &str) -> Option<String> {
        self.grupos_perfis()
            .into_iter()
            .find(|(_, membros)| membros.iter().any(|m| m == nome))
            .map(|(pasta, _)| pasta)
    }

    /// Agrupa os perfis de foco escolhidos numa pasta (saem da pasta
    /// anterior, se tinham). Nome de pasta repetido junta na mesma.
    pub fn agrupar_perfis(&mut self, pasta: &str, nomes: &[String]) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let pasta = pasta.trim();
        if !nome_valido(pasta) {
            return Err("Dê um nome à pasta, sem caractere escondido.".to_string());
        }
        let validos: Vec<String> = nomes
            .iter()
            .filter(|n| self.perfis.iter().any(|(p, _)| p == *n))
            .cloned()
            .collect();
        if validos.is_empty() {
            return Err("Selecione pelo menos um perfil de foco para agrupar.".to_string());
        }
        self.desagrupar_perfis(&validos);
        if let Some(obj) = self.config.as_object_mut() {
            let grupos = obj
                .entry("grupos_perfis_foco".to_string())
                .or_insert_with(|| json!({}));
            if grupos.get(pasta).and_then(|v| v.as_array()).is_none() {
                grupos[pasta] = json!([]);
            }
            if let Some(lista) = grupos[pasta].as_array_mut() {
                for nome in &validos {
                    if !lista.iter().any(|v| v.as_str() == Some(nome.as_str())) {
                        lista.push(json!(nome));
                    }
                }
            }
        }
        self.gravar_extras();
        self.registrar(&format!(
            "{} na pasta \"{pasta}\".",
            plural(validos.len(), "perfil agrupado", "perfis agrupados")
        ));
        Ok(())
    }

    /// Solta os perfis das pastas, sem apagar perfil nenhum.
    pub fn desagrupar_perfis(&mut self, nomes: &[String]) {
        if self.transicao_bloqueia("desagrupei os perfis") {
            return;
        }
        if let Some(grupos) = self
            .config
            .get_mut("grupos_perfis_foco")
            .and_then(|v| v.as_object_mut())
        {
            for membros in grupos.values_mut() {
                if let Some(lista) = membros.as_array_mut() {
                    lista.retain(|v| {
                        v.as_str().map(|n| !nomes.iter().any(|x| x == n)).unwrap_or(true)
                    });
                }
            }
            grupos.retain(|_, membros| {
                membros.as_array().map(|a| !a.is_empty()).unwrap_or(false)
            });
        }
        self.gravar_extras();
    }

    pub fn renomear_grupo(&mut self, velho: &str, novo: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let novo = novo.trim();
        if !nome_valido(novo) {
            return Err("Dê um nome à pasta, sem caractere escondido.".to_string());
        }
        if !objeto(&self.config, "grupos_perfis_foco")
            .map(|o| o.contains_key(velho))
            .unwrap_or(false)
        {
            return Err("Essa pasta não existe mais.".to_string());
        }
        if novo != velho
            && objeto(&self.config, "grupos_perfis_foco")
                .map(|o| o.contains_key(novo))
                .unwrap_or(false)
        {
            return Err("Já existe uma pasta com esse nome.".to_string());
        }
        if let Some(grupos) = self
            .config
            .get_mut("grupos_perfis_foco")
            .and_then(|v| v.as_object_mut())
        {
            if let Some(membros) = grupos.remove(velho) {
                grupos.insert(novo.to_string(), membros);
            }
        }
        self.gravar_extras();
        Ok(())
    }

    // ---- perfis de CPU e de configuração --------------------------

    fn chave_perfis(tipo: &str) -> &'static str {
        if tipo == "cpu" {
            "perfis_cpu"
        } else {
            "perfis_configuracao"
        }
    }

    fn chave_ligacoes(tipo: &str) -> &'static str {
        if tipo == "cpu" {
            "ligacoes_cpu"
        } else {
            "ligacoes_configuracao"
        }
    }

    pub fn nomes_ajustes(&self, tipo: &str) -> Vec<String> {
        objeto(&self.config, Self::chave_perfis(tipo))
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn ajustes_do_perfil(&self, tipo: &str, nome: &str) -> Value {
        self.config
            .get(Self::chave_perfis(tipo))
            .and_then(|v| v.get(nome))
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    /// Pacote das configurações atuais (só as chaves do tipo).
    pub fn ajustes_atuais(&self, tipo: &str) -> Value {
        let chaves = if tipo == "cpu" { AJUSTES_CPU } else { AJUSTES_CONFIGURACAO };
        let mut pacote = Map::new();
        for chave in chaves {
            if let Some(v) = self.config.get(*chave) {
                pacote.insert(chave.to_string(), v.clone());
            }
        }
        Value::Object(pacote)
    }

    /// Cria perfil de CPU/configuração a partir das configurações
    /// atuais, com o nome que a pessoa deu.
    pub fn criar_perfil_ajustes(&mut self, tipo: &str, nome: &str) -> Result<String, String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let nome = nome.trim();
        if !nome_valido(nome) {
            return Err("Dê um nome ao perfil, sem caractere escondido.".to_string());
        }
        if self.nomes_ajustes(tipo).iter().any(|n| n == nome) {
            return Err("Já existe um perfil com esse nome.".to_string());
        }
        let pacote = self.ajustes_atuais(tipo);
        if let Some(obj) = self.config.as_object_mut() {
            let perfis = obj
                .entry(Self::chave_perfis(tipo).to_string())
                .or_insert_with(|| json!({}));
            perfis[nome] = pacote;
        }
        self.gravar_extras();
        let rotulo = if tipo == "cpu" { "de CPU" } else { "de configuração" };
        self.registrar(&format!(
            "Perfil {rotulo} \"{nome}\" criado das configurações atuais."
        ));
        Ok(nome.to_string())
    }

    /// Perfil de CPU/configuração ligado a este perfil de foco.
    pub fn ligado_ao_foco(&self, tipo: &str, perfil_foco: &str) -> Option<String> {
        let nome = self
            .config
            .get(Self::chave_ligacoes(tipo))
            .and_then(|v| v.get(perfil_foco))
            .and_then(|v| v.as_str())?
            .to_string();
        self.nomes_ajustes(tipo)
            .iter()
            .any(|n| *n == nome)
            .then_some(nome)
    }

    /// Perfis de foco ligados a este perfil de CPU/configuração,
    /// com a pasta de cada um (para o rótulo com traço e parênteses).
    pub fn focos_ligados(&self, tipo: &str, nome: &str) -> Vec<(String, Option<String>)> {
        let mut ligados = Vec::new();
        if let Some(obj) = objeto(&self.config, Self::chave_ligacoes(tipo)) {
            for (foco, alvo) in obj {
                if alvo.as_str() == Some(nome)
                    && self.perfis.iter().any(|(n, _)| n == foco)
                {
                    ligados.push((foco.clone(), self.pasta_do_perfil(foco)));
                }
            }
        }
        ligados
    }

    pub fn ligar_ao_foco(
        &mut self,
        tipo: &str,
        perfil_foco: &str,
        nome: Option<&str>,
    ) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        if !self.perfis.iter().any(|(n, _)| n == perfil_foco) {
            return Err("Esse perfil de foco não existe mais.".into());
        }
        if let Some(nome) = nome {
            if !self.nomes_ajustes(tipo).iter().any(|n| n == nome) {
                return Err("Esse perfil ligado não existe mais.".into());
            }
        }
        if let Some(obj) = self.config.as_object_mut() {
            let ligacoes = obj
                .entry(Self::chave_ligacoes(tipo).to_string())
                .or_insert_with(|| json!({}));
            match nome {
                Some(nome) => {
                    ligacoes[perfil_foco] = json!(nome);
                }
                None => {
                    if let Some(m) = ligacoes.as_object_mut() {
                        m.remove(perfil_foco);
                    }
                }
            }
        }
        self.gravar_extras();
        Ok(())
    }

    /// Exclui perfil de CPU/configuração sem resíduo: pacote e
    /// ligações que apontavam para ele saem junto.
    pub fn excluir_ajustes(&mut self, tipo: &str, nome: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        if !self.nomes_ajustes(tipo).iter().any(|n| n == nome) {
            return Err("Esse perfil não existe mais.".into());
        }
        if let Some(perfis) = self.config.get_mut(Self::chave_perfis(tipo))
            .and_then(|v| v.as_object_mut())
        {
            perfis.remove(nome);
        }
        if let Some(ligacoes) = self.config.get_mut(Self::chave_ligacoes(tipo))
            .and_then(|v| v.as_object_mut())
        {
            ligacoes.retain(|_, alvo| alvo.as_str() != Some(nome));
        }
        self.gravar_extras();
        let rotulo = if tipo == "cpu" { "de CPU" } else { "de configuração" };
        self.registrar(&format!("Perfil {rotulo} \"{nome}\" excluído."));
        Ok(())
    }

    /// Aplica o pacote no `config` (só chaves do pacote fechado).
    fn aplicar_pacote(&mut self, tipo: &str, pacote: &Value) -> bool {
        let chaves = if tipo == "cpu" { AJUSTES_CPU } else { AJUSTES_CONFIGURACAO };
        if let Some(obj) = self.config.as_object_mut() {
            for chave in chaves {
                if let Some(v) = pacote.get(*chave) {
                    obj.insert(chave.to_string(), v.clone());
                }
            }
        }
        // Válvula acompanha o pacote de CPU na hora.
        self.valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .atualizar_config(valvula_ligada(&self.config), valvula_cpu_percent(&self.config));
        let ok = self.salvar_config();
        self.enviar_config_trabalhador();
        ok
    }

    /// Ao ativar um perfil de foco: aplica CPU e configuração ligados
    /// a ele, se houver. Sem ligação, nada muda. A ativação usa a
    /// versão interna (já está em transição); esta, com a trava,
    /// é a porta para chamador fora da transição, exercitada em
    /// teste.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn aplicar_ligados_do_perfil(&mut self, perfil_foco: &str) -> bool {
        if self.transicao_foco {
            return false;
        }
        self.aplicar_ligados_interno(perfil_foco)
    }

    pub(crate) fn aplicar_ligados_interno(&mut self, perfil_foco: &str) -> bool {
        let mut tudo = true;
        for tipo in ["cpu", "configuracao"] {
            if let Some(nome) = self.ligado_ao_foco(tipo, perfil_foco) {
                let pacote = self.ajustes_do_perfil(tipo, &nome);
                tudo &= self.aplicar_pacote(tipo, &pacote);
                let rotulo = if tipo == "cpu" { "de CPU" } else { "de configuração" };
                self.registrar(&format!(
                    "Perfil {rotulo} \"{nome}\" aplicado (ligado ao perfil \"{perfil_foco}\")."
                ));
            }
        }
        tudo
    }

    /// Foto das configurações que valem agora (registro da ativação).
    pub fn foto_configuracoes(&self) -> Value {
        let mut foto = Map::new();
        for tipo in ["cpu", "configuracao"] {
            if let Some(obj) = self.ajustes_atuais(tipo).as_object() {
                for (k, v) in obj {
                    foto.insert(k.clone(), v.clone());
                }
            }
        }
        Value::Object(foto)
    }

    // ---- duplicar e renomear (todos os tipos) ---------------------

    fn nome_copia(&self, tipo: &str, nome: &str) -> String {
        let existentes: BTreeSet<String> = match tipo {
            "foco" => self.nomes_perfis().into_iter().collect(),
            "prioridade" => self.nomes_prioridade().into_iter().collect(),
            _ => self.nomes_ajustes(tipo).into_iter().collect(),
        };
        // Primeira cópia é "(1)", a segunda "(2)", como no Explorador.
        let mut conjunto = existentes;
        conjunto.insert(nome.to_string());
        nome_disponivel(nome, &conjunto)
    }

    /// Duplica qualquer perfil com nome "<nome> (1)", "(2)"...
    /// Perfil de foco leva junto pasta e ligações; os outros são
    /// cópia do conteúdo, sem roubar ligação de ninguém.
    pub fn duplicar_perfil(&mut self, tipo: &str, nome: &str) -> Result<String, String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let existe = match tipo {
            "foco" => self.nomes_perfis().iter().any(|n| n == nome),
            "prioridade" => self.nomes_prioridade().iter().any(|n| n == nome),
            "cpu" | "configuracao" => self.nomes_ajustes(tipo).iter().any(|n| n == nome),
            _ => return Err("Não reconheci esse tipo de perfil. Nada foi alterado.".to_string()),
        };
        if !existe {
            return Err("Esse perfil não existe mais. Nada foi duplicado.".to_string());
        }
        let novo = self.nome_copia(tipo, nome);
        match tipo {
            "foco" => {
                let aplicativos = self.aplicativos_do_perfil(nome);
                self.perfis.push((novo.clone(), aplicativos));
                if let Some(pasta) = self.pasta_do_perfil(nome) {
                    let _ = self.agrupar_perfis(&pasta, std::slice::from_ref(&novo));
                }
                if let Some(ligacao) = self
                    .dados_prioridade
                    .get("links")
                    .and_then(|v| v.get(nome))
                    .cloned()
                {
                    if let Some(links) = self
                        .dados_prioridade
                        .get_mut("links")
                        .and_then(|v| v.as_object_mut())
                    {
                        links.insert(novo.clone(), ligacao);
                    }
                    self.salvar_prioridades();
                }
                for t in ["cpu", "configuracao"] {
                    if let Some(ligado) = self.ligado_ao_foco(t, nome) {
                        let _ = self.ligar_ao_foco(t, &novo, Some(&ligado));
                    }
                }
                self.salvar_perfis();
            }
            "prioridade" => {
                let niveis = self
                    .dados_prioridade
                    .get("profiles")
                    .and_then(|v| v.get(nome))
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                if let Some(perfis) = self
                    .dados_prioridade
                    .get_mut("profiles")
                    .and_then(|v| v.as_object_mut())
                {
                    perfis.insert(novo.clone(), niveis);
                }
                self.salvar_prioridades();
                self.enviar_config_trabalhador();
            }
            "cpu" | "configuracao" => {
                let pacote = self.ajustes_do_perfil(tipo, nome);
                if let Some(obj) = self.config.as_object_mut() {
                    let perfis = obj
                        .entry(Self::chave_perfis(tipo).to_string())
                        .or_insert_with(|| json!({}));
                    perfis[&novo] = pacote;
                }
                self.gravar_extras();
            }
            _ => return Err("Não reconheci esse tipo de perfil. Nada foi alterado.".to_string()),
        }
        self.registrar(&format!("Perfil \"{nome}\" duplicado como \"{novo}\"."));
        Ok(novo)
    }

    /// Renomeia qualquer perfil, levando junto pasta, ligações,
    /// vínculos de processo e seleção atual.
    pub fn renomear_perfil(&mut self, tipo: &str, velho: &str, novo: &str) -> Result<(), String> {
        if self.transicao_foco {
            return Err(Self::erro_transicao());
        }
        let novo = novo.trim();
        if !nome_valido(novo) {
            return Err("Dê um nome ao perfil, sem caractere escondido.".to_string());
        }
        let velho_existe = match tipo {
            "foco" => self.nomes_perfis().iter().any(|n| n == velho),
            "prioridade" => self.nomes_prioridade().iter().any(|n| n == velho),
            "cpu" | "configuracao" => self.nomes_ajustes(tipo).iter().any(|n| n == velho),
            _ => return Err("Não reconheci esse tipo de perfil. Nada foi alterado.".to_string()),
        };
        if !velho_existe {
            return Err("Esse perfil não existe mais. Nada foi renomeado.".to_string());
        }
        if novo == velho {
            return Ok(());
        }
        let existe = match tipo {
            "foco" => self.nomes_perfis().iter().any(|n| n == novo),
            "prioridade" => self.nomes_prioridade().iter().any(|n| n == novo),
            "cpu" | "configuracao" => self.nomes_ajustes(tipo).iter().any(|n| n == novo),
            _ => return Err("Não reconheci esse tipo de perfil. Nada foi alterado.".to_string()),
        };
        if existe {
            return Err("Já existe um perfil com esse nome.".to_string());
        }
        match tipo {
            "foco" => {
                for (nome, _) in &mut self.perfis {
                    if nome == velho {
                        *nome = novo.to_string();
                    }
                }
                for perfil in self.vinculos.values_mut() {
                    if perfil == velho {
                        *perfil = novo.to_string();
                    }
                }
                if let Some(links) = self
                    .dados_prioridade
                    .get_mut("links")
                    .and_then(|v| v.as_object_mut())
                {
                    if let Some(v) = links.remove(velho) {
                        links.insert(novo.to_string(), v);
                    }
                }
                if let Some(grupos) = self
                    .config
                    .get_mut("grupos_perfis_foco")
                    .and_then(|v| v.as_object_mut())
                {
                    for membros in grupos.values_mut() {
                        if let Some(lista) = membros.as_array_mut() {
                            for item in lista.iter_mut() {
                                if item.as_str() == Some(velho) {
                                    *item = json!(novo);
                                }
                            }
                        }
                    }
                }
                for t in ["cpu", "configuracao"] {
                    if let Some(ligacoes) = self
                        .config
                        .get_mut(Self::chave_ligacoes(t))
                        .and_then(|v| v.as_object_mut())
                    {
                        if let Some(v) = ligacoes.remove(velho) {
                            ligacoes.insert(novo.to_string(), v);
                        }
                    }
                }
                if self.perfil_em_uso == velho {
                    self.perfil_em_uso = novo.to_string();
                    self.atualizar_estado_json(&[
                        ("perfil_em_uso", json!(novo)),
                    ]);
                }
                let era_atual = self.perfil_atual == velho;
                if era_atual {
                    // Antes de selecionar: renomear não apaga a
                    // marcação manual da sessão.
                    self.perfil_atual = novo.to_string();
                }
                self.salvar_perfis();
                self.salvar_prioridades();
                self.salvar_vinculos();
                self.gravar_extras();
                if era_atual {
                    self.selecionar_perfil(novo);
                }
                self.enviar_config_trabalhador();
            }
            "prioridade" => {
                if let Some(perfis) = self
                    .dados_prioridade
                    .get_mut("profiles")
                    .and_then(|v| v.as_object_mut())
                {
                    if let Some(v) = perfis.remove(velho) {
                        perfis.insert(novo.to_string(), v);
                    }
                }
                if let Some(links) = self
                    .dados_prioridade
                    .get_mut("links")
                    .and_then(|v| v.as_object_mut())
                {
                    for lista in links.values_mut() {
                        if let Some(itens) = lista.as_array_mut() {
                            for item in itens.iter_mut() {
                                if item.as_str() == Some(velho) {
                                    *item = json!(novo);
                                }
                            }
                        }
                    }
                }
                if let Some(Some(nome)) = &mut self.prioridade_sessao {
                    if nome == velho {
                        *nome = novo.to_string();
                        self.atualizar_estado_json(&[
                            ("prioridade_sessao", json!(novo)),
                        ]);
                    }
                }
                let era = self.prioridade_selecionada() == velho;
                self.salvar_prioridades();
                self.enviar_config_trabalhador();
                if era {
                    self.selecionar_prioridade(novo);
                }
            }
            _ => {
                if let Some(perfis) = self
                    .config
                    .get_mut(Self::chave_perfis(tipo))
                    .and_then(|v| v.as_object_mut())
                {
                    if let Some(v) = perfis.remove(velho) {
                        perfis.insert(novo.to_string(), v);
                    }
                }
                if let Some(ligacoes) = self
                    .config
                    .get_mut(Self::chave_ligacoes(tipo))
                    .and_then(|v| v.as_object_mut())
                {
                    for alvo in ligacoes.values_mut() {
                        if alvo.as_str() == Some(velho) {
                            *alvo = json!(novo);
                        }
                    }
                }
                self.gravar_extras();
            }
        }
        self.registrar(&format!("Perfil \"{velho}\" renomeado para \"{novo}\"."));
        Ok(())
    }
}

/// Linhas legíveis de um pacote de CPU (Detalhes e registro).
/// Chave ausente é "não definido": pacote parcial não mostra o
/// padrão como se fosse o que vai aplicar — ausente não muda
/// nada ao aplicar.
pub fn linhas_ajustes_cpu(ajustes: &Value) -> Vec<String> {
    let ligado = |chave: &str| -> Option<bool> {
        ajustes.get(chave).and_then(|v| v.as_bool())
    };
    let estado = |chave: &str, ligado_txt: &str, desligado_txt: &str| -> String {
        match ligado(chave) {
            Some(true) => ligado_txt.to_string(),
            Some(false) => desligado_txt.to_string(),
            None => "não definido (não muda ao aplicar)".to_string(),
        }
    };
    let limite = match (
        ajustes.get("limitador_cpu_opcao").and_then(|v| v.as_str()),
        ajustes
            .get("limitador_cpu_personalizado_percent")
            .and_then(|v| v.as_f64()),
    ) {
        (Some("Personalizado"), Some(percent)) => {
            format!("{}% da CPU inteira", formatar_numero(percent))
        }
        (Some(opcao), _) => opcao.to_string(),
        (None, Some(percent)) => format!("{}% da CPU inteira", formatar_numero(percent)),
        (None, None) => "não definido (não muda ao aplicar)".to_string(),
    };
    let espera = match ajustes
        .get("limitador_cpu_gatilho_seg")
        .and_then(|v| v.as_i64())
    {
        Some(seg) => format!("{seg}s"),
        None => "não definido (não muda ao aplicar)".to_string(),
    };
    let nucleos = match ajustes.get("afinidade_nucleos_fundo").and_then(|v| v.as_i64()) {
        Some(n) => format!(" ({})", plural(n.max(0) as usize, "núcleo", "núcleos")),
        None => String::new(),
    };
    let valvula = match (
        ligado("valvula_escape_ligada"),
        ajustes
            .get("valvula_cpu_propria_percent")
            .and_then(|v| v.as_f64()),
    ) {
        (Some(ligada), Some(percent)) => format!(
            "{} (peso do próprio Modo Foco até {}% da CPU inteira)",
            if ligada { "ligada" } else { "desligada" },
            formatar_numero(percent)
        ),
        (Some(ligada), None) => {
            if ligada { "ligada".to_string() } else { "desligada".to_string() }
        }
        (None, _) => "não definido (não muda ao aplicar)".to_string(),
    };
    vec![
        format!(
            "Limitador de CPU: {}",
            estado("limitador_cpu_ligado", "ligado", "desligado")
        ),
        format!("Limite por aplicativo: {limite}"),
        format!("Espera antes de limitar: {espera}"),
        format!(
            "Aplicativos de fundo em poucos núcleos: {}{}",
            estado("afinidade_ligada", "ligado", "desligado"),
            nucleos
        ),
        format!(
            "Prioridade de disco dos aplicativos de fundo: {}",
            estado("prioridade_disco_ligada", "baixada", "normal")
        ),
        format!("Válvula de escape: {valvula}"),
    ]
}

/// Linhas legíveis de um pacote de configuração do app.
/// Ausente é "não definido", igual ao pacote de CPU.
pub fn linhas_ajustes_configuracao(ajustes: &Value) -> Vec<String> {
    let sim_nao = |chave: &str| -> String {
        match ajustes.get(chave).and_then(|v| v.as_bool()) {
            Some(true) => "sim".to_string(),
            Some(false) => "não".to_string(),
            None => "não definido (não muda ao aplicar)".to_string(),
        }
    };
    let atualizacao = match (
        ajustes
            .get("perguntar_atualizacao_aberto")
            .and_then(|v| v.as_bool()),
        ajustes
            .get("intervalo_atualizacao_minutos")
            .and_then(|v| v.as_i64()),
    ) {
        (Some(perguntar), Some(minutos)) => format!(
            "{} (a cada {} minutos)",
            if perguntar { "sim" } else { "não" },
            minutos
        ),
        (Some(perguntar), None) => {
            if perguntar { "sim".to_string() } else { "não".to_string() }
        }
        (None, _) => "não definido (não muda ao aplicar)".to_string(),
    };
    let ram = match ajustes.get("limitador_ram_mb").and_then(|v| v.as_f64()) {
        Some(mb) => format!("{} MB", formatar_numero(mb)),
        None => "não definido (não muda ao aplicar)".to_string(),
    };
    vec![
        format!("Reabrir aplicativos fechados ao desativar o foco: {}", sim_nao("reabrir_fechadas")),
        format!(
            "Desativar o foco quando o aplicativo vinculado fechar: {}",
            sim_nao("restaurar_ao_fechar_jogo")
        ),
        format!("Perguntar atualização com o aplicativo aberto: {atualizacao}"),
        format!("Fechar quem voltar durante o foco com mais de: {ram}"),
        format!("Oferecer foco quando um jogo abrir: {}", sim_nao("ativar_ao_abrir_jogo")),
        format!("Fechar no X vai para os ícones ocultos (continua rodando): {}", sim_nao("fechar_ocultos")),
        format!("Minimizar vai para os ícones ocultos (continua rodando): {}", sim_nao("minimizar_ocultos")),
    ]
}

fn formatar_numero(n: f64) -> String {
    if (n - n.round()).abs() < f64::EPSILON {
        format!("{}", n.round() as i64)
    } else {
        format!("{n:.1}").replace('.', ",")
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aplicar_ligados_respeita_transicao_e_sem_ligacao_nada_muda() {
        let (mut ponte, base) = crate::ponte::ponte_teste("ligados-perfil");
        // Sem ligação: aplica nada e devolve sucesso.
        assert!(ponte.aplicar_ligados_do_perfil("Jogo"));
        // Em transição: recusa sem tocar em nada.
        ponte.transicao_foco = true;
        assert!(!ponte.aplicar_ligados_do_perfil("Jogo"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn linhas_detalhes_cpu_e_configuracao() {
        let cpu = linhas_ajustes_cpu(&json!({
            "limitador_cpu_ligado": true,
            "limitador_cpu_opcao": "Personalizado",
            "limitador_cpu_personalizado_percent": 5.0,
            "limitador_cpu_gatilho_seg": 1,
            "afinidade_ligada": true,
            "afinidade_nucleos_fundo": 2,
            "prioridade_disco_ligada": true,
            "valvula_escape_ligada": true,
            "valvula_cpu_propria_percent": 10.0
        }));
        assert!(cpu.iter().any(|l| l == "Limite por aplicativo: 5% da CPU inteira"), "{cpu:?}");
        assert!(cpu.iter().any(|l| l.contains("2 núcleos")), "{cpu:?}");
        let cfg = linhas_ajustes_configuracao(&json!({"reabrir_fechadas": true, "limitador_ram_mb": 250.0}));
        assert!(cfg[0].ends_with("sim"), "{cfg:?}");
        assert!(cfg.iter().any(|l| l.contains("250 MB")), "{cfg:?}");
        // Pacote parcial: ausente é "não definido", nunca o
        // padrão (válvula ligada) como se fosse aplicar.
        let parcial = linhas_ajustes_cpu(&json!({"limitador_cpu_ligado": false}));
        assert!(
            parcial.iter().any(|l| l.contains("Válvula de escape: não definido")),
            "{parcial:?}"
        );
        assert!(
            !parcial.iter().any(|l| l.contains("Válvula de escape: ligada")),
            "{parcial:?}"
        );
        let parcial_cfg = linhas_ajustes_configuracao(&json!({}));
        assert!(
            parcial_cfg.iter().all(|l| l.contains("não definido")),
            "{parcial_cfg:?}"
        );
    }
}
