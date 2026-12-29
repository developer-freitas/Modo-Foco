//! Limitador de CPU, afinidade, disco e válvula de escape.

use super::*;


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
        return vec!["Foco desativado: o limitador só vigia durante o foco.".to_string()];
    }
    let nomes_historico: BTreeSet<String> =
        historico.iter().map(|i| i.name.to_lowercase()).collect();
    let bases_historico: BTreeSet<String> = nomes_historico
        .iter()
        .map(|n| nome_base_cpu(n).to_lowercase())
        .collect();
    let nomes_desistidos: BTreeSet<String> = desistidos
        .iter()
        .map(|n| nome_base_cpu(n).to_lowercase())
        .collect();
    let mut linhas: Vec<String> = Vec::new();
    if !erro.is_empty() {
        linhas.push(format!("O limitador encontrou um erro: {erro}"));
    }
    if !limitador_ligado {
        linhas.push("Limitador desligado na opção acima.".to_string());
        for info in historico {
            let desistido =
                nomes_desistidos.contains(&nome_base_cpu(&info.name).to_lowercase());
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
            "{}  -  usando {:.1}%  -  limite {:.1}%  ({} parte(s) do aplicativo)",
            info.nome, info.uso, info.teto, info.processos
        );
        if info.motivo.is_empty() {
            linha.push_str("  -  limitado");
        } else {
            linha.push_str(&format!("  -  {}", info.motivo));
        }
        linhas.push(linha);
    }
    let bases_status: BTreeSet<String> = nomes_status
        .iter()
        .map(|n| nome_base_cpu(n).to_lowercase())
        .collect();
    for nome in desistidos {
        let base = nome_base_cpu(nome).to_lowercase();
        if !bases_status.contains(&base) && !bases_historico.contains(&base) {
            linhas.push(format!(
                "{nome}  -  abre de novo toda hora; o limitador desistiu desta vez"
            ));
        }
    }
    for info in historico {
        if nomes_status.contains(&info.name.to_lowercase()) {
            continue;
        }
        let desistido = nomes_desistidos.contains(&nome_base_cpu(&info.name).to_lowercase());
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
        linhas.push(format!("... e mais {resto} nesta ativação (lista cortada)"));
    }
    linhas
}

pub(crate) fn linha_historico_cpu(info: &ItemHistorico, desistido: bool) -> String {
    let desde = hora_local(info.desde);
    let mut linha = if info.limitado_agora {
        format!(
            "{}  -  limitado agora  -  usando {:.1}%  -  limite {:.1}%  ({} parte(s) do aplicativo)",
            info.name,
            info.uso.unwrap_or(0.0),
            info.teto,
            info.processos
        )
    } else if info.rodando == Some(true) {
        format!(
            "{}  -  já limitado nesta ativação  -  usando {:.1}% agora",
            info.name,
            info.uso.unwrap_or(0.0)
        )
    } else if info.rodando == Some(false) {
        format!("{}  -  já limitado nesta ativação; fechado", info.name)
    } else {
        format!("{}  -  já limitado nesta ativação", info.name)
    };
    linha.push_str(&format!("  -  pico {:.1}%  -  desde {desde}", info.pico));
    if desistido {
        linha.push_str("  -  abre de novo toda hora; o limitador desistiu desta vez");
    }
    linha
}

impl EstadoPonte {
    pub fn limitador_ligado(&self) -> bool {
        self.config_bool("limitador_cpu_ligado", false)
    }

    pub fn teto_limitador(&self) -> (String, f64, f64) {
        teto_do_config(&self.config, self.nucleos_fisicos())
    }

    pub fn definir_limitador(&mut self, ligado: bool, opcao: &str, personalizado: f64, espera_seg: i64) {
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
            .unwrap_or(3)
            .clamp(0, 30)
    }

    pub fn afinidade_ligada(&self) -> bool {
        self.config_bool("afinidade_ligada", false)
    }

    pub fn nucleos_fundo(&self) -> i64 {
        let valor = self
            .config
            .get("afinidade_nucleos_fundo")
            .and_then(|v| v.as_i64())
            .unwrap_or(2);
        clamp_nucleos_fundo(valor, self.nucleos_fisicos() as i64)
    }

    pub fn opcoes_nucleos_fundo(&self) -> Vec<i64> {
        opcoes_nucleos_fundo(self.nucleos_fisicos() as i64)
    }

    pub fn disco_ligado(&self) -> bool {
        self.config_bool("prioridade_disco_ligada", false)
    }

    pub fn definir_fundo(&mut self, afinidade: bool, nucleos: i64, disco: bool) {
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
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert("valvula_escape_ligada".to_string(), json!(ligada));
            objeto.insert(
                "valvula_cpu_propria_percent".to_string(),
                json!(limite_cpu.clamp(1.0, 50.0)),
            );
        }
        self.salvar_config();
        self.valvula = ValvulaEscape::new(ligada, limite_cpu);
        self.enviar_config_trabalhador();
    }

    /// Registro da válvula gravado nas configurações (últimas 50).
    #[allow(dead_code)]
    pub fn registro_valvula(&self) -> Vec<String> {
        self.config
            .get("valvula_registro")
            .and_then(|v| v.as_array())
            .map(|itens| {
                itens
                    .iter()
                    .filter_map(|item| {
                        let quando = item.get("quando").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let motivo = item.get("motivo").and_then(|v| v.as_str()).unwrap_or("");
                        Some(format!("[{}] {}", data_hora_local(quando), motivo))
                    })
                    .collect()
            })
            .unwrap_or_default()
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
            "limitador" => {
                self.definir_config_bool("limitador_cpu_ligado", false);
                self.registrar("Válvula de escape desligou o limitador de CPU.");
            }
            "fundo" => {
                if let Some(objeto) = self.config.as_object_mut() {
                    objeto.insert("afinidade_ligada".to_string(), json!(false));
                    objeto.insert("prioridade_disco_ligada".to_string(), json!(false));
                }
                self.salvar_config();
                self.enviar_config_trabalhador();
                self.registrar(
                    "Válvula de escape desligou núcleos e disco do fundo.",
                );
            }
            "foco" | "tudo" => {
                if self.foco_ativo {
                    self.desativar_foco();
                    self.registrar("Válvula de escape desativou o foco.");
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
