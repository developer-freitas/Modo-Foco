//! Limitador de CPU, afinidade, disco e válvula de escape.

use super::*;

/// Porcentagem com vírgula decimal, igual ao Gerenciador de
/// Tarefas em português: "2,5%", nunca "2.5%".
fn pct(valor: f64) -> String {
    format!("{valor:.1}").replace('.', ",")
}


/// Texto da lista do limitador, igual ao `linhas_status_cpu` do Python:
/// nunca mente (foco desligado, limitador desligado e erro aparecem),
/// histórico da ativação continua visível, corte em 50 linhas.
pub fn linhas_status_cpu(
    status: &[StatusCpu],
    desistidos: &[String],
    foco_ativo: bool,
    limitador_ligado: bool,
    erro: &str,
    historico: &[ItemHistorico],
) -> Vec<String> {
    if !foco_ativo {
        return vec!["Foco desativado: o limitador só age durante o foco.".to_string()];
    }
    // Desistido casa pela chave única do lower, igual à
    // válvula/limpeza/trabalhadora — nunca pelo nome de
    // exibição (serviço de launcher exibido com outro nome).
    let chave = modo_foco_core::valve::chave_desistido;
    let chaves_historico: BTreeSet<String> =
        historico.iter().map(|i| chave(&i.lower)).collect();
    let nomes_desistidos: BTreeSet<String> =
        desistidos.iter().map(|n| chave(n)).collect();
    let mut linhas: Vec<String> = Vec::new();
    if !erro.is_empty() {
        linhas.push("Pode não estar limitando: deu um erro no limitador. Desative e ative o foco; se continuar, feche e abra o Modo Foco.".to_string());
    }
    if !limitador_ligado {
        linhas.push("Limitador desligado na opção acima.".to_string());
        for info in historico {
            let desistido = nomes_desistidos.contains(&chave(&info.lower));
            linhas.push(linha_historico_cpu(info, desistido));
        }
        return linhas;
    }
    let mut ordenado: Vec<&StatusCpu> = status.iter().collect();
    ordenado.sort_by(|a, b| b.uso.partial_cmp(&a.uso).unwrap_or(std::cmp::Ordering::Equal));
    let mut nomes_status: BTreeSet<String> = BTreeSet::new();
    for info in ordenado {
        nomes_status.insert(info.nome.to_lowercase());
        let mut linha = format!(
            "{}  -  usando {}%  -  limite {}%  ({})",
            info.nome,
            pct(info.uso),
            pct(info.teto),
            plural(info.processos, "parte", "partes")
        );
        if info.motivo.is_empty() {
            linha.push_str("  -  limitado");
        } else {
            linha.push_str(&format!("  -  {}", info.motivo));
        }
        linhas.push(linha);
    }
    let chaves_status: BTreeSet<String> =
        status.iter().map(|i| chave(&i.lower)).collect();
    for nome in desistidos {
        let base = chave(nome);
        if !chaves_status.contains(&base) && !chaves_historico.contains(&base) {
            linhas.push(format!(
                "{nome}  -  abre de novo toda hora; o limitador desistiu desta vez"
            ));
        }
    }
    for info in historico {
        if nomes_status.contains(&info.name.to_lowercase()) {
            continue;
        }
        let desistido = nomes_desistidos.contains(&chave(&info.lower));
        linhas.push(linha_historico_cpu(info, desistido));
    }
    if linhas.is_empty() {
        linhas.push(
            "Nada limitado nesta ativação, e ninguém acima do limite.".to_string(),
        );
    }
    if linhas.len() > 50 {
        let resto = linhas.len() - 50;
        linhas.truncate(50);
        linhas.push(format!("... e mais {resto} ({} no total)", resto + 50));
    }
    linhas
}

pub(crate) fn linha_historico_cpu(info: &ItemHistorico, desistido: bool) -> String {
    let desde = hora_local(info.desde);
    let mut linha = if info.limitado_agora {
        format!(
            "{}  -  limitado agora  -  usando {}%  -  limite {}%  ({})",
            info.name,
            pct(info.uso.unwrap_or(0.0)),
            pct(info.teto),
            plural(info.processos, "parte", "partes")
        )
    } else if info.rodando == Some(true) {
        format!(
            "{}  -  já limitado nesta ativação  -  usando {}% agora",
            info.name,
            pct(info.uso.unwrap_or(0.0))
        )
    } else if info.rodando == Some(false) {
        format!("{}  -  já limitado nesta ativação; fechado", info.name)
    } else {
        format!("{}  -  já limitado nesta ativação", info.name)
    };
    linha.push_str(&format!("  -  pico {}%  -  desde {desde}", pct(info.pico)));
    if desistido {
        linha.push_str("  -  abre de novo toda hora; o limitador desistiu desta vez");
    }
    linha
}

impl EstadoPonte {
    pub fn limitador_ligado(&self) -> bool {
        self.config_bool("limitador_cpu_ligado", true)
    }

    pub fn teto_limitador(&self) -> (String, f64, f64) {
        teto_do_config(&self.config, self.nucleos_fisicos())
    }

    pub fn definir_limitador(&mut self, ligado: bool, opcao: &str, personalizado: f64, espera_seg: i64) {
        if self.transicao_bloqueia("mudei o limitador") {
            return;
        }
        if self.foco_ativo {
            for chave in ["limitador_cpu_ligado", "limitador_cpu_opcao",
                "limitador_cpu_personalizado_percent", "limitador_cpu_gatilho_seg",
                "limitador_cpu_percent", "limitador_cpu_nucleos", "limitador_cpu_personalizado"] {
                self.config_mudada_na_sessao.insert(chave.to_string());
            }
        }
        let base = self.nucleos_fisicos().max(1) as f64;
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("limitador_cpu_ligado".to_string(), json!(ligado));
            objeto.insert("limitador_cpu_opcao".to_string(), json!(opcao));
            objeto.insert(
                "limitador_cpu_personalizado_percent".to_string(),
                json!(personalizado),
            );
            objeto.insert(
                "limitador_cpu_gatilho_seg".to_string(),
                json!(espera_seg.clamp(0, 30)),
            );
            // Compatibilidade com o Python, que grava o teto e o
            // equivalente em núcleos junto da opção.
            let teto = match opcao {
                "Meio núcleo" => 50.0 / base,
                "Dois núcleos" => 200.0 / base,
                "Personalizado" => personalizado,
                _ => 100.0 / base,
            };
            objeto.insert("limitador_cpu_percent".to_string(), json!(teto));
            objeto.insert(
                "limitador_cpu_nucleos".to_string(),
                json!(teto * base / 100.0),
            );
            objeto.insert(
                "limitador_cpu_personalizado".to_string(),
                json!(personalizado * base / 100.0),
            );
        }
        self.salvar_config();
        self.enviar_config_trabalhador();
    }

    pub fn espera_limitador(&self) -> i64 {
        self.config
            .get("limitador_cpu_gatilho_seg")
            .and_then(|v| v.as_i64())
            .unwrap_or(1)
            .clamp(0, 30)
    }

    pub fn afinidade_ligada(&self) -> bool {
        self.config_bool("afinidade_ligada", true)
    }

    pub fn nucleos_fundo(&self) -> i64 {
        let valor = self
            .config
            .get("afinidade_nucleos_fundo")
            .and_then(|v| v.as_i64())
            .unwrap_or(1);
        clamp_nucleos_fundo(valor, self.nucleos_fisicos() as i64)
    }

    pub fn opcoes_nucleos_fundo(&self) -> Vec<i64> {
        opcoes_nucleos_fundo(self.nucleos_fisicos() as i64)
    }

    pub fn disco_ligado(&self) -> bool {
        self.config_bool("prioridade_disco_ligada", true)
    }

    pub fn definir_fundo(&mut self, afinidade: bool, nucleos: i64, disco: bool) {
        if self.transicao_bloqueia("mudei o fundo") {
            return;
        }
        if self.foco_ativo {
            for chave in ["afinidade_ligada", "afinidade_nucleos_fundo", "prioridade_disco_ligada"] {
                self.config_mudada_na_sessao.insert(chave.to_string());
            }
        }
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("afinidade_ligada".to_string(), json!(afinidade));
            objeto.insert("afinidade_nucleos_fundo".to_string(), json!(nucleos));
            objeto.insert("prioridade_disco_ligada".to_string(), json!(disco));
        }
        self.salvar_config();
        self.enviar_config_trabalhador();
    }

    pub fn valvula_ligada(&self) -> bool {
        valvula_ligada(&self.config)
    }

    pub fn valvula_limite_cpu(&self) -> f64 {
        valvula_cpu_percent(&self.config)
    }

    pub fn definir_valvula(&mut self, ligada: bool, limite_cpu: f64) {
        if self.transicao_bloqueia("mudei a válvula") {
            return;
        }
        if self.foco_ativo {
            for chave in ["valvula_escape_ligada", "valvula_cpu_propria_percent"] {
                self.config_mudada_na_sessao.insert(chave.to_string());
            }
        }
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("valvula_escape_ligada".to_string(), json!(ligada));
            objeto.insert(
                "valvula_cpu_propria_percent".to_string(),
                json!(limite_cpu.clamp(1.0, 50.0)),
            );
        }
        self.salvar_config();
        // Mesma instância compartilhada, contadores preservados:
        // sair do campo sem mudar valor não zera a contagem.
        self.valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .atualizar_config(ligada, limite_cpu);
        self.enviar_config_trabalhador();
    }

    /// Aplica um evento da válvula: grava registro e pendente, escreve
    /// no registro da aba Foco e executa a ação final quando ela vem.
    pub(crate) fn aplicar_evento_valvula(&mut self, evento: EventoValvula) {
        let agora = agora_epoch();
        let entrada = json!({
            "quando": agora,
            "tipo": evento.tipo,
            "motivo": evento.motivo,
            "grave": evento.grave,
            "ignorado": evento.ignorado,
            "vezes": evento.vezes,
        });
        if let Some(objeto) = self.config.as_object_mut() {
            let registro = objeto
                .entry("valvula_registro".to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = registro.as_array_mut() {
                itens.push(entrada);
                if itens.len() > 50 {
                    let excesso = itens.len() - 50;
                    itens.drain(..excesso);
                }
            }
            let pendentes = objeto
                .entry("valvula_pendentes".to_string())
                .or_insert_with(|| json!([]));
            if let Some(itens) = pendentes.as_array_mut() {
                itens.push(json!(evento.motivo));
                if itens.len() > 10 {
                    let excesso = itens.len() - 10;
                    itens.drain(..excesso);
                }
            }
        }
        self.pendentes.push(evento.motivo.clone());
        if self.pendentes.len() > 10 {
            let excesso = self.pendentes.len() - 10;
            self.pendentes.drain(..excesso);
        }
        self.salvar_config();
        self.registrar(&format!("Válvula de escape: {}", evento.motivo));
        match evento.acao.as_str() {
            "limitador" | "fundo" => {
                // Ação final desliga a parte afetada de verdade
                // (limitador vira false, nunca religa).
                if let Some(registro) =
                    aplicar_acao_no_config(&evento.acao, &mut self.config)
                {
                    // Ação da válvula durante o foco persiste:
                    // desativar não religa o que ela desligou. Só
                    // as chaves da ação dela ficam marcadas: ação
                    // do limitador não congela afinidade/disco.
                    if self.foco_ativo {
                        for chave in chaves_acao_valvula(&evento.acao) {
                            self.config_mudada_na_sessao.insert(chave.to_string());
                        }
                    }
                    self.salvar_config();
                    self.enviar_config_trabalhador();
                    self.registrar(registro);
                }
            }
            "foco" | "tudo" => {
                if self.transicao_foco {
                    self.desativar_pendente = Some(self.sessao_foco);
                } else if self.foco_ativo {
                    match self.desativar_foco() {
                        Ok(()) => self.registrar("Válvula de escape desativou o foco."),
                        Err(erro) => self.registrar(&erro),
                    }
                }
            }
            _ => {}
        }
    }

    /// Avisos pendentes da válvula, mostrados ao desativar/reabrir.
    pub fn tomar_pendentes(&mut self) -> Vec<String> {
        let pendentes = std::mem::take(&mut self.pendentes);
        if !pendentes.is_empty() {
            if let Some(objeto) = self.config.as_object_mut() {
                objeto.insert("valvula_pendentes".to_string(), json!([]));
            }
            self.salvar_config();
        }
        pendentes
    }
}


/// Chaves que cada ação final da válvula muda no config: só
/// elas são marcadas como mudadas na sessão.
pub(crate) fn chaves_acao_valvula(acao: &str) -> &'static [&'static str] {
    match acao {
        "limitador" => &["limitador_cpu_ligado"],
        "fundo" => &["afinidade_ligada", "prioridade_disco_ligada"],
        _ => &[],
    }
}

#[cfg(test)]
mod testes_ajustes {
    use super::*;

    #[test]
    fn acao_valvula_marca_so_as_chaves_dela() {
        assert_eq!(chaves_acao_valvula("limitador"), ["limitador_cpu_ligado"]);
        assert_eq!(
            chaves_acao_valvula("fundo"),
            ["afinidade_ligada", "prioridade_disco_ligada"]
        );
        assert!(chaves_acao_valvula("foco").is_empty());
        assert!(chaves_acao_valvula("tudo").is_empty());
    }
}
