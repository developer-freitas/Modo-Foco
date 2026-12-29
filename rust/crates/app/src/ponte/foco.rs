//! Confirmar, ativar e desativar o foco; fechar e reabrir aplicativos.

use super::*;

impl EstadoPonte {

    // ---- ativar e desativar --------------------------------------

    /// Permitidos da ativação: marcações atuais + dependências +
    /// WebView2 dos donos permitidos. Permitido fechado continua
    /// permitido (quando abrir, não fecha).
    pub(crate) fn permitidos_da_ativacao(&self, grupos: &[Grupo]) -> BTreeSet<String> {
        let base: BTreeSet<String> = self
            .marcados
            .iter()
            .filter(|m| !m.starts_with("webview2:"))
            .cloned()
            .collect();
        let com_dependencias = with_dependencies(base.iter().map(|s| s.as_str()));
        expand_webview_allowed(&com_dependencias, grupos)
    }

    /// O que vai fechar se ativar agora (nomes para a confirmação).
    /// Vazio também ativa: foco sem nada para fechar é foco válido.
    #[allow(dead_code)]
    pub fn o_que_vai_fechar(&self) -> Result<Vec<String>, String> {
        Ok(self.o_que_vai_fechar_grupos()?.iter().map(|g| g.0.clone()).collect())
    }

    /// Os grupos que vão fechar (nome, se é WebView2 com dono, se é órfã),
    /// para os avisos da confirmação, iguais aos do Python.
    pub fn o_que_vai_fechar_grupos(&self) -> Result<Vec<(String, bool, bool)>, String> {
        if self.atualizando {
            return Err(
                "Atualização em andamento: espere terminar para ativar o foco."
                    .to_string(),
            );
        }
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = self.permitidos_da_ativacao(&grupos);
        Ok(grupos
            .iter()
            .filter(|g| !permitidos.contains(&g.lower))
            .map(|g| (g.name.clone(), g.is_webview && !g.orphan, g.is_webview && g.orphan))
            .collect())
    }

    /// Ativa de verdade: confere cada fechamento na válvula, fecha com
    /// educação (dono antes, WebView2 por último), prioridade alta nos
    /// permitidos, energia máxima, barra quieta e estado.json.
    pub fn ativar_foco(&mut self) -> Result<(), String> {
        let plano = self.preparar_ativacao()?;
        let fechados = plano.executar_fechamento();
        self.concluir_ativacao(plano, fechados);
        Ok(())
    }

    /// Prepara a ativacao (valvula conferida) sem fechar nada ainda:
    /// o fechamento educado roda fora da thread da janela, igual ao
    /// worker do Python, e a conclusao volta para a interface.
    pub fn preparar_ativacao(&mut self) -> Result<PlanoAtivacao, String> {
        if self.foco_ativo {
            return Err("Foco ja esta ativo.".to_string());
        }
        if self.atualizando {
            return Err(
                "Atualização em andamento: espere terminar para ativar o foco."
                    .to_string(),
            );
        }
        let (processos, janelas, meu_pid, pai_pid) = foto_processos();
        let grupos = group_apps(&processos, &janelas, meu_pid, pai_pid);
        let permitidos = self.permitidos_da_ativacao(&grupos);
        // Conferência da válvula antes de fechar qualquer coisa.
        let mut para_fechar: Vec<Grupo> = Vec::new();
        for grupo in grupos.iter().filter(|g| !permitidos.contains(&g.lower)) {
            if let Some(evento) = self.valvula.conferir_fechamento(&grupo.lower) {
                let acao = evento.acao.clone();
                self.aplicar_evento_valvula(evento);
                if acao == "tudo" {
                    return Err(
                        "Válvula de escape: fechamento fora da lista se repetiu; \
                         nada foi fechado."
                            .to_string(),
                    );
                }
                continue; // ignora este e continua o resto
            }
            para_fechar.push(grupo.clone());
        }
        let reabrir = self.config_bool("reabrir_fechadas", true);
        Ok(PlanoAtivacao { para_fechar, processos, permitidos, reabrir })
    }

    /// Conclui a ativacao depois do fechamento: prioridade, energia,
    /// barra, estado.json e vigilancia ligada.
    pub fn concluir_ativacao(&mut self, plano: PlanoAtivacao, fechados: Vec<String>) {
        let permitidos = plano.permitidos;
        let processos = plano.processos;
        let reabrir = plano.reabrir;
        let caminhos: Vec<String> = if reabrir {
            let mut unicos: Vec<String> = fechados;
            unicos.sort();
            unicos.dedup();
            unicos
        } else {
            Vec::new()
        };
        // Prioridade alta no que ficou rodando do perfil.
        for processo in &processos {
            if permitidos.contains(&processo.lower) {
                modo_foco_win::definir_prioridade_processo(
                    processo.pid,
                    PrioridadeProcesso::Alta,
                );
            }
        }
        let plano_anterior = modo_foco_win::plano_energia_atual();
        modo_foco_win::definir_plano_energia(modo_foco_win::PLANO_ALTO_DESEMPENHO);
        let barra_anterior = modo_foco_win::barra_tarefas_quieta();
        let estado = json!({
            "closed_paths": caminhos,
            "previous_scheme": plano_anterior,
            "taskbar_before": {
                "SearchboxTaskbarMode": barra_anterior.as_ref().and_then(|b| b.pesquisa),
                "TaskbarDa": barra_anterior.as_ref().and_then(|b| b.widgets),
            },
            "allowed": permitidos.iter().collect::<Vec<_>>(),
        });
        gravar_json(&self.pasta_dados.join("estado.json"), &estado);
        self.foco_ativo = true;
        self.permitidos_sessao = permitidos;
        self.perfil_em_uso = self.perfil_atual.clone();
        self.limitados_status.clear();
        self.limitados_historico.clear();
        self.desistidos.clear();
        self.erro_limitador.clear();
        self.enviar_config_trabalhador();
        self.registrar(&format!(
            "Foco ativado com o perfil \"{}\".",
            self.perfil_em_uso
        ));
    }

    /// Aceita uma oferta: seleciona perfil (e prioridade, se veio),
    /// marca o aplicativo como permitido e ativa.
    pub fn aceitar_oferta(&mut self, oferta: &Oferta) -> Result<(), String> {
        self.selecionar_perfil(&oferta.perfil);
        self.marcados.insert(oferta.aplicativo.clone());
        for dep in dependencies_of(&oferta.aplicativo) {
            self.marcados.insert(dep.to_string());
        }
        self.aplicativo_sessao = Some(oferta.aplicativo.clone());
        self.prioridade_sessao = Some(oferta.prioridade.clone());
        if let Some(prioridade) = &oferta.prioridade {
            self.selecionar_prioridade(prioridade);
        }
        self.ativar_foco()
    }

    /// Desativa restaurando tudo: energia, barra, prioridade normal,
    /// reabre o que fechou (aplicativo, não a sessão) e limpa o estado.
    pub fn desativar_foco(&mut self) {
        if !self.foco_ativo {
            return;
        }
        self.foco_ativo = false;
        // Trabalhadora para de vigiar/limitar e restaura fundo antes.
        self.enviar_config_trabalhador();
        let estado = ler_json_objeto(&self.pasta_dados.join("estado.json"))
            .unwrap_or_else(|| json!({}));
        if let Some(plano) = estado.get("previous_scheme").and_then(|v| v.as_str()) {
            modo_foco_win::definir_plano_energia(plano);
        }
        let barra = modo_foco_win::ValoresBarraTarefas {
            pesquisa: estado
                .get("taskbar_before")
                .and_then(|b| b.get("SearchboxTaskbarMode"))
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
            widgets: estado
                .get("taskbar_before")
                .and_then(|b| b.get("TaskbarDa"))
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
        };
        // Igual ao Python: valor antigo ausente não é restaurado nem
        // apagado; só volta o que existia.
        if barra.pesquisa.is_some() || barra.widgets.is_some() {
            modo_foco_win::restaurar_barra_tarefas(&barra);
        }
        let (processos, _, _, _) = foto_processos();
        for processo in &processos {
            if self.permitidos_sessao.contains(&processo.lower) {
                modo_foco_win::definir_prioridade_processo(
                    processo.pid,
                    PrioridadeProcesso::Normal,
                );
            }
        }
        if let Some(caminhos) = estado.get("closed_paths").and_then(|v| v.as_array()) {
            for caminho in caminhos.iter().filter_map(|c| c.as_str()) {
                let nome = caminho
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                // Ajudante interno não reabre sozinho: o dono traz ele.
                if [
                    "helper",
                    "webhelper",
                    "crashpad",
                    "update",
                    "webview",
                    "widget",
                    "textinput",
                    "backgroundtask",
                    "feedprovider",
                    "crossdevice",
                    "gamebar",
                    "gamingservices",
                ]
                .iter()
                .any(|palavra| nome.contains(palavra))
                {
                    continue;
                }
                let pasta = Path::new(caminho).parent();
                modo_foco_win::abrir_caminho(caminho, pasta);
            }
        }
        let _ = std::fs::remove_file(self.pasta_dados.join("estado.json"));
        self.permitidos_sessao.clear();
        self.aplicativo_sessao = None;
        self.prioridade_sessao = None;
        self.limitados_status.clear();
        self.limitados_historico.clear();
        self.desistidos.clear();
        self.erro_limitador.clear();
        self.enviar_config_trabalhador();
        self.registrar("Foco desativado: tudo voltou ao normal.");
    }

    // ---- assistente, atalho e cópias antigas ---------------------

}

/// Plano de ativacao pronto para fechar fora da thread da janela.
pub struct PlanoAtivacao {
    para_fechar: Vec<Grupo>,
    processos: Vec<ProcessoCore>,
    permitidos: BTreeSet<String>,
    reabrir: bool,
}

impl PlanoAtivacao {
    /// Fechamento educado (esperas incluidas): chamar em thread propria.
    pub fn executar_fechamento(&self) -> Vec<String> {
        fechar_grupos(&self.para_fechar, &self.processos)
    }
}

/// Fecha os grupos com educação: dono antes, WebView2 por último;
/// espera 3 segundos e encerra o que sobrou. Devolve os caminhos dos
/// aplicativos fechados (para reabrir ao desativar).
pub(crate) fn fechar_grupos(grupos: &[Grupo], processos: &[ProcessoCore]) -> Vec<String> {
    let mut caminhos: Vec<String> = Vec::new();
    let (webviews, donos): (Vec<&Grupo>, Vec<&Grupo>) =
        grupos.iter().partition(|g| g.is_webview);
    let mut donos_sobreviventes: BTreeSet<String> = BTreeSet::new();
    for grupo in &donos {
        for pid in &grupo.pids {
            modo_foco_win::fechar_educado(*pid);
        }
    }
    if !donos.is_empty() {
        std::thread::sleep(Duration::from_secs(3));
    }
    let vivos: BTreeSet<u32> = modo_foco_win::listar_processos()
        .into_iter()
        .map(|p| p.pid)
        .collect();
    for grupo in &donos {
        let mut sobrou = false;
        for pid in &grupo.pids {
            if vivos.contains(pid) {
                if !modo_foco_win::encerrar(*pid) {
                    sobrou = true;
                }
            }
        }
        if sobrou {
            donos_sobreviventes.insert(grupo.lower.clone());
        } else if !grupo.path.is_empty() {
            caminhos.push(grupo.path.clone());
        }
    }
    // WebView2: órfão fecha sozinho; com dono, só se o dono fechou.
    for grupo in &webviews {
        if !grupo.orphan && donos_sobreviventes.contains(&grupo.owner) {
            continue;
        }
        for pid in &grupo.pids {
            modo_foco_win::fechar_educado(*pid);
        }
    }
    if !webviews.is_empty() {
        std::thread::sleep(Duration::from_millis(500));
        let vivos: BTreeSet<u32> = modo_foco_win::listar_processos()
            .into_iter()
            .map(|p| p.pid)
            .collect();
        for grupo in &webviews {
            if !grupo.orphan && donos_sobreviventes.contains(&grupo.owner) {
                continue;
            }
            for pid in &grupo.pids {
                if vivos.contains(pid) {
                    modo_foco_win::encerrar(*pid);
                }
            }
        }
    }
    let _ = processos;
    caminhos
}
