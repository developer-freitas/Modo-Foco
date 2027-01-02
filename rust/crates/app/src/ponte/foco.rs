//! Confirmar, ativar e desativar o foco; fechar e reabrir aplicativos.
//!
//! Ordem da ativação (leva 2): foto -> válvula -> estado.json
//! gravado -> perfis ligados -> fechar -> prioridade/energia/
//! barra. Se gravar o estado falhar, nada fecha e nada muda.
//! A confirmação da tela é o conjunto exato que fecha: aplicativo
//! que abriu durante o diálogo não fecha nesta ativação e entra
//! nos permitidos da sessão para a vigilância não fechar depois.

use super::*;
use modo_foco_win::{EstadoValorBarra, LeituraBarraTarefas};

/// Um aplicativo que o foco fechou de verdade, com a foto de se
/// ele tinha janela visível no momento de fechar.
pub struct Fechado {
    pub caminho: String,
    pub nome: String,
    pub lower: String,
    pub tinha_janela: bool,
    /// Foto pós-fechamento confirmou que fechou. `false` =
    /// desconhecido (leitura falhou): não registra como fechado
    /// nem relança duplicado ao desativar.
    pub confirmado: bool,
}

/// Um aplicativo que vai fechar nesta ativação, já classificado
/// para a confirmação: comum, aviso forte e/ou desconhecido
/// marcado (prateleira dos desconhecidos, marcado para fechar).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemFechar {
    pub nome: String,
    /// Fecha junto com o aplicativo principal (nunca sozinho).
    pub com_dono: bool,
    /// Sem aplicativo principal aberto: fecha sozinho.
    pub orfa: bool,
    /// Risco escrito do aviso forte, quando houver.
    pub aviso_forte: Option<String>,
    pub lower: String,
    /// Desconhecido marcado para fechar: pede caixinha própria.
    pub desconhecido: bool,
    /// Instâncias confirmadas (pid:criação): cópia nova do mesmo
    /// executável aberta durante o diálogo não fecha junto.
    pub instancias: Vec<String>,
}

pub(crate) const TITULO_AVISO_FORTE: &str =
    "Atenção — fechar estes pode interromper o que está rodando:";
pub(crate) const CAIXA_AVISO_FORTE: &str = "Entendi, fechar mesmo assim";
pub(crate) const TITULO_DESCONHECIDOS: &str = "Atenção — aplicativos desconhecidos marcados";
pub(crate) const TEXTO_DESCONHECIDOS: &str =
    "Não sei o que são nem se são seguros. Fechar pode interromper trabalho ou serviço que você usa.";
pub(crate) const CAIXA_DESCONHECIDOS: &str = "Entendi, fechar os desconhecidos mesmo assim";
pub(crate) const NOTA_CONFIRMACAO: &str =
    "Quem tiver trabalho não salvo pede para salvar. O que não fechar sozinho é encerrado depois.";

/// Confirmação de ativação montada (lógica pura, testável sem
/// janela): quem fecha, em que seção, e quais caixinhas são
/// obrigatórias antes de o botão Ativar foco concluir.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfirmacaoAtivacao {
    pub comuns: Vec<String>,
    pub avisos: Vec<(String, String)>,
    pub desconhecidos: Vec<String>,
    pub notas: Vec<String>,
}

impl ConfirmacaoAtivacao {
    pub fn montar(itens: &[ItemFechar]) -> ConfirmacaoAtivacao {
        let mut confirmacao = ConfirmacaoAtivacao::default();
        for item in itens {
            if item.com_dono {
                confirmacao.notas.push(format!(
                    "{} fecha junto com o aplicativo principal.",
                    item.nome
                ));
            } else if item.orfa {
                confirmacao.notas.push(format!(
                    "{} está sem aplicativo principal aberto e fecha sozinho.",
                    item.nome
                ));
            }
            if let Some(risco) = &item.aviso_forte {
                confirmacao.avisos.push((item.nome.clone(), risco.clone()));
            }
            if item.desconhecido {
                confirmacao.desconhecidos.push(item.nome.clone());
            }
            if item.aviso_forte.is_none() && !item.desconhecido {
                confirmacao.comuns.push(item.nome.clone());
            }
        }
        confirmacao
    }

    /// Caixinhas obrigatórias, na ordem em que aparecem: aviso
    /// forte primeiro, desconhecidos depois. Sem seção, sem
    /// caixinha; com as duas, duas independentes.
    pub fn caixinhas_obrigatorias(&self) -> Vec<&'static str> {
        let mut caixas = Vec::new();
        if !self.avisos.is_empty() {
            caixas.push(CAIXA_AVISO_FORTE);
        }
        if !self.desconhecidos.is_empty() {
            caixas.push(CAIXA_DESCONHECIDOS);
        }
        caixas
    }

    /// Ativar foco só conclui com todas as caixinhas marcadas.
    /// Regra pura exercitada em teste; quem impõe na tela é o
    /// diálogo genérico, com os índices de
    /// `caixinhas_obrigatorias`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pode_ativar(&self, marcadas: &[bool]) -> bool {
        self.primeira_nao_marcada(marcadas).is_none()
    }

    /// Primeira caixinha obrigatória ainda desmarcada (é nela
    /// que o foco começa e para onde ele volta ao bloquear).
    /// Regra pura exercitada em teste, igual a `pode_ativar`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn primeira_nao_marcada(&self, marcadas: &[bool]) -> Option<usize> {
        (0..self.caixinhas_obrigatorias().len())
            .find(|i| !marcadas.get(*i).copied().unwrap_or(false))
    }

    pub fn linhas_comuns(&self) -> Vec<String> {
        lista_cortada(&self.comuns)
    }

    pub fn linhas_avisos(&self) -> Vec<String> {
        let linhas: Vec<String> = self
            .avisos
            .iter()
            .map(|(nome, risco)| format!("{nome} — {risco}"))
            .collect();
        lista_cortada(&linhas)
    }

    pub fn linhas_desconhecidos(&self) -> Vec<String> {
        lista_cortada(&self.desconhecidos)
    }
}

/// Lista da confirmação cortada em 25, dizendo quantos faltam e
/// o total: "... e mais 3 (28 no total)".
fn lista_cortada(linhas: &[String]) -> Vec<String> {
    let mut saida: Vec<String> = linhas.iter().take(25).cloned().collect();
    if linhas.len() > 25 {
        saida.push(format!(
            "... e mais {} ({} no total)",
            linhas.len() - 25,
            linhas.len()
        ));
    }
    saida
}

fn barra_para_json(leitura: Option<&LeituraBarraTarefas>) -> Value {
    let um = |estado: Option<EstadoValorBarra>| match estado {
        Some(EstadoValorBarra::Valor(v)) => json!({"estado": "valor", "valor": v}),
        Some(EstadoValorBarra::Ausente) => json!({"estado": "ausente"}),
        Some(EstadoValorBarra::Ilegivel) => json!({"estado": "ilegivel"}),
        None => json!({"estado": "ilegivel"}),
    };
    json!({
        "SearchboxTaskbarMode": um(leitura.map(|l| l.pesquisa)),
        "TaskbarDa": um(leitura.map(|l| l.widgets)),
    })
}

/// O que restaurar da barra ao desativar, carregando o estado
/// da leitura desde a ativação: formato novo distingue
/// ausente/valor/ilegível e restaura por
/// `restaurar_barra_tarefas_estado` (ilegível nunca tocado);
/// formato antigo (número ou null do Python) usa a API antiga,
/// que só apaga o 0 que a barra quieta escreveu.
enum BarraParaRestaurar {
    Estado(LeituraBarraTarefas),
    Antigo(modo_foco_win::ValoresBarraTarefas),
}

fn barra_de_json(estado: &Value) -> Option<BarraParaRestaurar> {
    let guardado = estado.get("taskbar_before")?;
    let formato_novo = ["SearchboxTaskbarMode", "TaskbarDa"]
        .iter()
        .any(|chave| guardado.get(chave).map(|v| v.is_object()).unwrap_or(false));
    if formato_novo {
        let um = |chave: &str| -> EstadoValorBarra {
            match guardado.get(chave) {
                Some(Value::Object(obj)) => match obj.get("estado").and_then(|v| v.as_str()) {
                    Some("valor") => obj
                        .get("valor")
                        .and_then(|v| v.as_u64())
                        .and_then(|v| u32::try_from(v).ok())
                        .map(EstadoValorBarra::Valor)
                        .unwrap_or(EstadoValorBarra::Ilegivel),
                    Some("ausente") => EstadoValorBarra::Ausente,
                    // "ilegivel" ou estado torto: nunca tocado.
                    _ => EstadoValorBarra::Ilegivel,
                },
                // Mistura torta de formatos: na dúvida, ilegível.
                _ => EstadoValorBarra::Ilegivel,
            }
        };
        return Some(BarraParaRestaurar::Estado(LeituraBarraTarefas {
            pesquisa: um("SearchboxTaskbarMode"),
            widgets: um("TaskbarDa"),
        }));
    }
    let um = |chave: &str| -> Option<u32> {
        guardado
            .get(chave)
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok())
    };
    let valores = modo_foco_win::ValoresBarraTarefas {
        pesquisa: um("SearchboxTaskbarMode"),
        widgets: um("TaskbarDa"),
    };
    if valores.pesquisa.is_none() && valores.widgets.is_none() {
        None
    } else {
        Some(BarraParaRestaurar::Antigo(valores))
    }
}

/// Aviso exato quando só a barra de tarefas não volta: declara o
/// que travou e onde conferir, sem prender o foco ativo.
fn aviso_barra_nao_voltou() -> &'static str {
    "Foco desativado e o resto voltou, mas o Windows recusou voltar a barra de tarefas (pesquisa e Widgets). Confira em Configurações > Personalização > Barra de tarefas."
}

impl EstadoPonte {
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

    /// O que vai fechar, com o executável de cada um: a tela
    /// confirma este conjunto e a ativação fecha exatamente ele.
    pub fn o_que_vai_fechar_grupos(&mut self) -> Result<Vec<ItemFechar>, String> {
        if self.transicao_foco {
            return Err("Já estou ativando ou desativando o foco; espere terminar.".into());
        }
        if self.atualizando {
            return Err("Atualização em andamento: espere terminar para ativar o foco.".into());
        }
        // Oferta cancelada na confirmação anterior expira aqui:
        // a sessão dela não contamina esta ativação manual.
        if self.oferta_estado == 2 {
            self.cancelar_oferta_pendente();
        } else if self.oferta_estado == 1 {
            self.oferta_estado = 2;
        }
        let (processos, janelas, meu_pid, pai_pid, pai_identidade) = foto_processos_valida()
            .ok_or_else(|| "Não consegui ler os processos agora; tente de novo.".to_string())?;
        let grupos = group_apps_com_pai(&processos, &janelas, meu_pid, pai_pid, pai_identidade.as_ref());
        let permitidos = self.permitidos_da_ativacao(&grupos);
        let mut fechar: Vec<ItemFechar> = grupos
            .iter()
            .filter(|g| !permitidos.contains(&g.lower))
            .map(|g| ItemFechar {
                nome: g.name.clone(),
                com_dono: g.is_webview && !g.orphan,
                orfa: g.is_webview && g.orphan,
                aviso_forte: aviso_forte(&g.lower).map(|r| r.to_string()),
                lower: g.lower.clone(),
                desconhecido: false,
                instancias: g.identidades.iter().map(|id| id.chave()).collect(),
            })
            .collect();
        for identificado in super::catalogo::grupos_identificados(
            &processos, meu_pid, pai_pid, pai_identidade.as_ref(), &self.pasta_dados, &self.pasta_app,
        ) {
            if self.fechar_manual.contains(&identificado.lower) {
                // Desconhecido marcado para fechar: a confirmação
                // mostra a seção própria com caixinha obrigatória.
                fechar.push(ItemFechar {
                    nome: identificado.nome_exibicao.clone(),
                    com_dono: false,
                    orfa: false,
                    aviso_forte: aviso_forte(&identificado.lower).map(|r| r.to_string()),
                    lower: identificado.lower.clone(),
                    desconhecido: true,
                    instancias: identificado.identidades.iter().map(|id| id.chave()).collect(),
                });
            }
        }
        self.confirmacao_instancias = Some(
            fechar
                .iter()
                .map(|item| {
                    (
                        item.lower.clone(),
                        item.instancias.iter().cloned().collect::<BTreeSet<String>>(),
                    )
                })
                .collect(),
        );
        Ok(fechar)
    }

    /// Cancela a oferta preparada que não virou ativação: sessão,
    /// perfil e prioridade voltam ao que estavam antes dela.
    pub(crate) fn cancelar_oferta_pendente(&mut self) {
        if self.oferta_estado == 0 {
            return;
        }
        self.oferta_estado = 0;
        self.aplicativo_sessao = None;
        self.prioridade_sessao = None;
        if let Some((perfil, prioridade, marcados)) = self.oferta_anterior.take() {
            self.perfil_atual = perfil;
            self.marcados = marcados;
            if let Some(objeto) = self.dados_prioridade.as_object_mut() {
                objeto.insert("selected".to_string(), json!(prioridade));
            }
            self.definir_config("perfil_foco_selecionado", json!(self.perfil_atual.clone()));
            self.salvar_prioridades();
        }
        self.enviar_config_trabalhador();
    }

    /// Negado pela válvula: sai de fechar_manual e fica
    /// protegido na sessão; nunca fecha sem nova confirmação.
    pub(crate) fn aplicar_negado_valvula(&mut self, lower: &str) {
        self.fechar_manual.remove(lower);
        self.fechar_manual_pendentes.remove(lower);
        self.protegidos_sessao.insert(lower.to_string());
        self.permitidos_sessao.insert(lower.to_string());
        self.persistir_sessao_estado();
    }

    /// Proteção/mudança de sessão persiste no estado.json na
    /// hora: fechar e reabrir o Modo Foco no meio do foco não
    /// perde quem foi protegido nem quem foi confirmado.
    pub(crate) fn persistir_sessao_estado(&mut self) {
        if !self.foco_ativo {
            return;
        }
        let originais: Vec<Value> = self
            .prioridades_originais
            .values()
            .map(|(identidade, nivel)| json!({"identidade": identidade, "nivel": nivel}))
            .collect();
        self.atualizar_estado_json(&[
            (
                "fechar_manual",
                json!(self.fechar_manual.iter().collect::<Vec<_>>()),
            ),
            (
                "protegidos_sessao",
                json!(self.protegidos_sessao.iter().collect::<Vec<_>>()),
            ),
            (
                "protegidos_instancias",
                json!(self.protegidos_instancias.iter().collect::<Vec<_>>()),
            ),
            (
                "allowed",
                json!(self.permitidos_sessao.iter().collect::<Vec<_>>()),
            ),
            ("prioridades_originais", json!(originais)),
        ]);
    }

    pub(crate) fn conferir_fechamento_autorizado(&mut self, nome: &str) -> Result<bool, String> {
        let decisao = self
            .valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .conferir_fechamento(nome, &self.fechar_manual);
        match decisao {
            DecisaoFechamento::Autorizado => Ok(true),
            DecisaoFechamento::Negado(evento) => {
                if let Some(evento) = evento {
                    let acao = evento.acao.clone();
                    self.aplicar_evento_valvula(evento);
                    if acao == "tudo" {
                        return Err(
                            "Não fechei nada: um fechamento fora do que você confirmou se repetiu. \
                             Nenhuma configuração mudou. Ative o foco de novo para confirmar a lista."
                                .to_string(),
                        );
                    }
                }
                Ok(false)
            }
        }
    }

    /// Foto das configurações que os perfis ligados podem mudar,
    /// para devolver exatamente ao desativar.
    fn foto_config_antes_ligados(&self) -> Value {
        let mut foto = Map::new();
        for chave in modo_foco_core::export_import::AJUSTES_CPU
            .iter()
            .chain(modo_foco_core::export_import::AJUSTES_CONFIGURACAO.iter())
        {
            foto.insert(
                chave.to_string(),
                self.config.get(*chave).cloned().unwrap_or(Value::Null),
            );
        }
        Value::Object(foto)
    }

    pub(crate) fn restaurar_config_antes_ligados(&mut self) -> bool {
        let Some(foto) = self.config_antes_ligados.clone() else {
            return true;
        };
        if let Some(obj) = self.config.as_object_mut() {
            if let Some(foto_obj) = foto.as_object() {
                for (chave, valor) in foto_obj {
                    // Mudança que a pessoa fez durante o foco fica:
                    // a foto de antes dos ligados não apaga.
                    if self.config_mudada_na_sessao.contains(chave) {
                        continue;
                    }
                    if valor.is_null() {
                        obj.remove(chave);
                    } else {
                        obj.insert(chave.clone(), valor.clone());
                    }
                }
            }
        }
        self.valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .atualizar_config(valvula_ligada(&self.config), valvula_cpu_percent(&self.config));
        let ok = self.salvar_config();
        if ok {
            self.config_antes_ligados = None;
            self.config_mudada_na_sessao.clear();
        }
        self.enviar_config_trabalhador();
        ok
    }

    /// Prepara a ativação fechando exatamente `confirmados`
    /// (executáveis confirmados na tela). Grava o estado antes de
    /// aplicar qualquer coisa; falhou gravar, aborta sem mudar
    /// configuração nenhuma.
    pub fn preparar_ativacao(
        &mut self,
        confirmados: &BTreeSet<String>,
    ) -> Result<PlanoAtivacao, String> {
        if self.transicao_foco {
            return Err("Já estou ativando ou desativando o foco; espere terminar.".into());
        }
        if self.foco_ativo {
            return Err("Foco já está ativo.".into());
        }
        if self.atualizando {
            return Err("Atualização em andamento: espere terminar para ativar o foco.".into());
        }
        // Sem trabalhadora não há vigilância nem limitador:
        // bloqueia com aviso em vez de ativar pelado.
        if !self.garantir_trabalhador() {
            return Err(
                "Não consegui ligar a vigilância do foco, então não ativei nada. Feche e abra o Modo Foco e tente de novo."
                    .into(),
            );
        }
        if !self.perfis.iter().any(|(n, _)| n == &self.perfil_atual) {
            return Err("O perfil selecionado não existe mais; escolha outro perfil.".into());
        }
        self.transicao_foco = true;
        let resultado = self.preparar_ativacao_interna(confirmados);
        if resultado.is_err() {
            self.transicao_foco = false;
        }
        resultado
    }

    fn preparar_ativacao_interna(
        &mut self,
        confirmados: &BTreeSet<String>,
    ) -> Result<PlanoAtivacao, String> {
        let (processos, janelas, meu_pid, pai_pid, pai_identidade) = foto_processos_valida()
            .ok_or_else(|| "Não consegui ler os processos agora; nada foi fechado.".to_string())?;
        let grupos = group_apps_com_pai(&processos, &janelas, meu_pid, pai_pid, pai_identidade.as_ref());
        let identificados = super::catalogo::grupos_identificados(
            &processos, meu_pid, pai_pid, pai_identidade.as_ref(), &self.pasta_dados, &self.pasta_app,
        );
        let mut permitidos = self.permitidos_da_ativacao(&grupos);
        for identificado in &identificados {
            if !self.fechar_manual.contains(&identificado.lower) {
                permitidos.insert(identificado.lower.clone());
            }
        }
        // Válvula antes de qualquer mudança de configuração:
        // abortando aqui, config fica como estava.
        let mut para_fechar: Vec<Grupo> = Vec::new();
        let candidatos: Vec<Grupo> = grupos
            .iter()
            .filter(|g| !permitidos.contains(&g.lower))
            .cloned()
            .collect();
        // Confirmação por instância: só fecha a cópia confirmada.
        let confirmadas = self.confirmacao_instancias.take();
        let mut protegidas_instancias: BTreeSet<String> = BTreeSet::new();
        let filtrar_instancias = |grupo: &Grupo,
                                  protegidas: &mut BTreeSet<String>|
         -> Option<Grupo> {
            filtrar_instancias_confirmadas(grupo, confirmadas.as_ref(), protegidas)
        };
        for grupo in &candidatos {
            if !confirmados.contains(&grupo.lower) {
                // Abriu durante a confirmação: não fecha nesta
                // ativação e a vigilância também não fecha depois.
                permitidos.insert(grupo.lower.clone());
                continue;
            }
            if self.conferir_fechamento_autorizado(&grupo.lower.clone())? {
                if let Some(filtrado) = filtrar_instancias(grupo, &mut protegidas_instancias) {
                    para_fechar.push(filtrado);
                } else {
                    permitidos.insert(grupo.lower.clone());
                }
            } else {
                permitidos.insert(grupo.lower.clone());
                self.aplicar_negado_valvula(&grupo.lower);
            }
        }
        for identificado in &identificados {
            if !self.fechar_manual.contains(&identificado.lower) {
                continue;
            }
            if !confirmados.contains(&identificado.lower) {
                permitidos.insert(identificado.lower.clone());
                continue;
            }
            if self.conferir_fechamento_autorizado(&identificado.lower.clone())? {
                let grupo = super::catalogo::grupo_para_fechar(identificado);
                if let Some(filtrado) = filtrar_instancias(&grupo, &mut protegidas_instancias) {
                    para_fechar.push(filtrado);
                } else {
                    permitidos.insert(identificado.lower.clone());
                }
            } else {
                // G1: válvula negou o desconhecido marcado. Sai de
                // fechar_manual e fica protegido na sessão: a
                // vigilância nunca fecha sem nova confirmação.
                self.aplicar_negado_valvula(&identificado.lower);
                permitidos.insert(identificado.lower.clone());
                self.registrar(&format!(
                    "{} não foi fechado e fica protegido nesta sessão do foco.",
                    identificado.lower
                ));
            }
        }
        self.protegidos_instancias = protegidas_instancias;
        let perfil = self.perfil_atual.clone();
        let reabrir = self.config_bool("reabrir_fechadas", false);
        // Originais antes de aplicar: prioridade, energia, barra.
        let mut prioridades_originais: BTreeMap<
            String,
            (modo_foco_core::types::IdentidadeProcesso, String),
        > = BTreeMap::new();
        for processo in &processos {
            if permitidos.contains(&processo.lower)
                && modo_foco_core::identidade::identidade_forte(processo)
                && !modo_foco_core::catalog::is_protected(&processo.lower)
                && !modo_foco_core::catalog::is_nao_oferecer(&processo.lower)
            {
                if let Some(original) = modo_foco_win::prioridade_processo_atual(processo.pid) {
                    let nome_original =
                        Some(nome_nivel_prioridade(original).to_string());
                    if let Some(nome_original) = nome_original {
                        let identidade = processo.identidade();
                        prioridades_originais
                            .insert(identidade.chave(), (identidade, nome_original));
                    }
                }
            }
        }
        let plano_anterior = modo_foco_win::plano_energia_atual();
        let barra_leitura = modo_foco_win::ler_barra_tarefas();
        let config_antes = self.foto_config_antes_ligados();
        let tem_ligado = self.ligado_ao_foco("cpu", &perfil).is_some()
            || self.ligado_ao_foco("configuracao", &perfil).is_some();
        // Preliminar nasce sem quem relançar: só o estado final,
        // gravado depois do fechamento confirmado, libera
        // relançar. Falha ao gravar o final não relança duplicado
        // a partir do planejado.
        let estado = json!({
            "closed_paths": [],
            "preliminar": true,
            "background_without_window": [],
            "previous_scheme": plano_anterior,
            "previous_scheme_legivel": plano_anterior.is_some(),
            "taskbar_before": barra_para_json(barra_leitura.as_ref()),
            "allowed": permitidos.iter().collect::<Vec<_>>(),
            "perfil_em_uso": perfil,
            "aplicativo_sessao": self.aplicativo_sessao,
            "prioridade_sessao": match &self.prioridade_sessao {
                None => Value::Null,
                Some(None) => json!(""),
                Some(Some(nome)) => json!(nome),
            },
            "config_antes_ligados": if tem_ligado { config_antes.clone() } else { Value::Null },
            "fechar_manual": self.fechar_manual.iter().collect::<Vec<_>>(),
            "protegidos_sessao": self.protegidos_sessao.iter().collect::<Vec<_>>(),
            "protegidos_instancias": self.protegidos_instancias.iter().collect::<Vec<_>>(),
            "prioridades_originais": prioridades_originais.values()
                .map(|(identidade, nivel)| json!({"identidade": identidade, "nivel": nivel}))
                .collect::<Vec<_>>(),
        });
        // Estado gravado ANTES de fechar/aplicar. Não gravou, não ativa.
        if !gravar_json(&self.pasta_dados.join("estado.json"), &estado) {
            let aviso = "Não consegui guardar o que seria fechado; nada foi fechado e nenhuma configuração mudou. Confira o espaço livre e tente de novo.".to_string();
            self.erro_gravacao = Some(aviso.clone());
            return Err(aviso);
        }
        // Só agora os perfis ligados entram (depois da válvula e
        // do estado gravado); falhando gravar, desfaz tudo.
        if tem_ligado {
            self.config_antes_ligados = Some(config_antes);
            if !self.aplicar_ligados_interno(&perfil) {
                let _ = self.restaurar_config_antes_ligados();
                let _ = std::fs::remove_file(self.pasta_dados.join("estado.json"));
                return Err(
                    "Não consegui aplicar as configurações do perfil ligado; nada foi fechado. Tente ativar de novo."
                        .into(),
                );
            }
        }
        self.prioridades_originais = prioridades_originais;
        // Oferta virou ativação: sessão vale, anterior não volta.
        self.oferta_estado = 0;
        self.oferta_anterior = None;
        Ok(PlanoAtivacao {
            para_fechar,
            processos,
            permitidos,
            reabrir,
            perfil,
            plano_anterior,
            barra_leitura,
            estado_preliminar: estado,
        })
    }


    /// Conclui depois do fechamento: prioridade, energia, barra e
    /// estado final. Falha parcial é avisada, nunca escondida.
    pub fn concluir_ativacao(
        &mut self,
        plano: PlanoAtivacao,
        fechados: Vec<Fechado>,
    ) -> Result<(), String> {
        if !self.transicao_foco {
            return Err("Não há ativação em andamento para concluir.".into());
        }
        let mut falhas: Vec<String> = Vec::new();
        let permitidos = plano.permitidos;
        let processos = plano.processos;
        let reabrir = plano.reabrir;
        let perfil_plano = if self.perfis.iter().any(|(n, _)| n == &plano.perfil) {
            plano.perfil.clone()
        } else {
            // Perfil morreu no meio: não grava perfil morto.
            let vivo = self.perfil_atual.clone();
            self.registrar(&format!(
                "O perfil \"{}\" não existe mais; o foco ficou com \"{vivo}\".",
                plano.perfil
            ));
            vivo
        };
        let mut nomes_fechados: Vec<String> = Vec::new();
        let mut nao_confirmados: Vec<String> = Vec::new();
        for fechado in &fechados {
            if fechado.confirmado {
                if !nomes_fechados.contains(&fechado.nome) {
                    nomes_fechados.push(fechado.nome.clone());
                }
            } else if !nao_confirmados.contains(&fechado.nome) {
                nao_confirmados.push(fechado.nome.clone());
            }
        }
        if !nao_confirmados.is_empty() {
            self.registrar(&format!(
                "Não consegui confirmar se {} fechou; não vou reabrir duplicado ao desativar.",
                nao_confirmados.join(", ")
            ));
        }
        let fechados: Vec<Fechado> = fechados.into_iter().filter(|f| f.confirmado).collect();
        let sem_janela: Vec<String> = if reabrir {
            let mut nomes: Vec<String> = fechados
                .iter()
                .filter(|f| modo_reabrir(&f.lower, f.tinha_janela) == ModoReabrir::SemJanela)
                .map(|f| f.nome.clone())
                .collect();
            nomes.sort();
            nomes.dedup();
            nomes
        } else {
            Vec::new()
        };
        if reabrir {
            // Fechou sem caminho conhecido: não há o que relançar
            // ao desativar. Declarado no registro, sem amolecer o
            // fechamento (fechou igual).
            let mut sem_caminho: Vec<String> = fechados
                .iter()
                .filter(|f| f.caminho.is_empty())
                .map(|f| f.nome.clone())
                .collect();
            sem_caminho.sort();
            sem_caminho.dedup();
            if !sem_caminho.is_empty() {
                self.registrar(&format!(
                    "{} não reabre sozinho ao desativar: não sei onde ele fica. Abra na mão depois.",
                    sem_caminho.join(", ")
                ));
            }
        }
        let caminhos: Vec<Value> = if reabrir {
            let mut vistos: BTreeSet<String> = BTreeSet::new();
            caminhos_para_reabrir(
                fechados.iter().map(|f| (f.caminho.as_str(), f.lower.as_str(), f.tinha_janela)),
            )
            .into_iter()
            .filter(|(c, _)| vistos.insert(c.to_lowercase()))
            .map(|(c, modo)| json!({"path": c, "com_janela": modo == ModoReabrir::ComJanela}))
            .collect()
        } else {
            Vec::new()
        };
        // Nível do perfil de prioridade manda; Alta só para quem
        // não tem nível no perfil (nada de Alta por 30s contra ele).
        let niveis_sessao = niveis_da_sessao(
            &self.dados_prioridade,
            &perfil_plano,
            &self.prioridade_sessao,
        );
        for processo in &processos {
            if permitidos.contains(&processo.lower)
                && modo_foco_core::identidade::identidade_forte(processo)
                && !modo_foco_core::catalog::is_protected(&processo.lower)
                && !modo_foco_core::catalog::is_nao_oferecer(&processo.lower)
            {
                let identidade = processo.identidade();
                // Original ilegível: não aplica, senão não há o
                // que devolver ao desativar.
                if !self.prioridades_originais.contains_key(&identidade.chave()) {
                    continue;
                }
                let nivel = nivel_ao_concluir(&niveis_sessao, &processo.lower);
                if !modo_foco_win::definir_prioridade_processo_identidade(
                    identidade.pid,
                    nivel,
                    &identidade.lower,
                    &identidade.path,
                    identidade.criado_em,
                ) && modo_foco_win::conferir_identidade(
                    identidade.pid, &identidade.lower, &identidade.path, identidade.criado_em)
                {
                    falhas.push(format!("prioridade de {}", processo.lower));
                }
            }
        }
        // Energia só muda com original legível guardado.
        match &plano.plano_anterior {
            Some(_) => {
                if !modo_foco_win::definir_plano_energia(modo_foco_win::PLANO_ALTO_DESEMPENHO) {
                    falhas.push("plano de energia".into());
                }
            }
            None => self.registrar(
                "Não mexi no plano de energia nesta ativação."),
        }
        match &plano.barra_leitura {
            Some(_) => {
                if modo_foco_win::barra_tarefas_quieta().is_none() {
                    falhas.push("barra de tarefas".into());
                }
            }
            None => self.registrar(
                "Não mexi na barra de tarefas nesta ativação."),
        }
        // Estado final com quem fechou de verdade.
        let mut estado = plano.estado_preliminar.clone();
        if let Some(obj) = estado.as_object_mut() {
            obj.insert("closed_paths".into(), json!(caminhos));
            obj.insert("background_without_window".into(), json!(sem_janela));
            obj.insert("perfil_em_uso".into(), json!(perfil_plano.clone()));
            obj.insert(
                "protegidos_sessao".into(),
                json!(self.protegidos_sessao.iter().collect::<Vec<_>>()),
            );
            obj.insert(
                "fechar_manual".into(),
                json!(self.fechar_manual.iter().collect::<Vec<_>>()),
            );
            obj.insert(
                "protegidos_instancias".into(),
                json!(self.protegidos_instancias.iter().collect::<Vec<_>>()),
            );
            obj.insert("preliminar".into(), json!(false));
        }
        if !gravar_json(&self.pasta_dados.join("estado.json"), &estado) {
            falhas.push("guardar a lista de quem fechou".into());
        }
        if self.aplicativo_sessao.is_some() {
            // Oferta aceita virou ativação: marcação salva agora.
            self.salvar_perfil_atual_silencioso();
        }
        self.foco_ativo = true;
        // Sessão nova: evento velho da anterior é descartado.
        self.sessao_foco += 1;
        self.desativar_pendente = None;
        self.foco_compartilhado
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.permitidos_sessao = permitidos;
        self.perfil_em_uso = perfil_plano;
        self.limitados_status.clear();
        self.limitados_historico.clear();
        self.desistidos.clear();
        self.erro_limitador.clear();
        self.transicao_foco = false;
        self.enviar_config_trabalhador();
        let ram = modo_foco_win::ram_status()
            .map(|r| format!(" Memória agora: {:.1} de {:.1} GB usados ({}%).", r.usado_gb, r.total_gb, r.carga_percent))
            .unwrap_or_default();
        let registro_ativacao = json!({
            "quando": agora_epoch(),
            "perfil": self.perfil_em_uso,
            "fechados": nomes_fechados,
            "reabrir_sem_janela": sem_janela,
            "configuracoes": self.foto_configuracoes(),
        });
        if !gravar_json(&self.pasta_dados.join("ultima-ativacao.json"), &registro_ativacao) {
            falhas.push("guardar o registro desta ativação".into());
        }
        self.ultima_ativacao = Some(registro_ativacao);
        self.registrar(&texto_ultima_ativacao(
            agora_epoch(),
            &self.perfil_em_uso.clone(),
            &nomes_fechados,
        ));
        self.registrar(&format!(
            "Foco ativado com o perfil \"{}\".{}",
            self.perfil_em_uso, ram
        ));
        // Foco já está ativo: falha parcial é aviso no registro,
        // nunca erro de ativação (a tela não diz que não ativou).
        if !falhas.is_empty() {
            let aviso = format!(
                "Foco ativado, mas isto não deu certo: {}. Ao desativar, volto o que der; confira o registro.",
                falhas.join(", "));
            self.erro_gravacao = Some(aviso.clone());
            self.registrar(&aviso);
        }
        Ok(())
    }

    /// Prepara uma oferta aceita (vínculo ou jogo): seleciona o
    /// perfil, marca o aplicativo como permitido e guarda a
    /// sessão. Quem ativa é o caminho único com confirmação.
    pub fn preparar_oferta(&mut self, oferta: &Oferta) -> Result<(), String> {
        if self.transicao_foco || self.foco_ativo {
            return Err("O foco já está ativo ou mudando, então não ativei de novo.".into());
        }
        if !self.perfis.iter().any(|(n, _)| n == &oferta.perfil) {
            return Err(format!("O perfil \"{}\" não existe mais.", oferta.perfil));
        }
        // Guarda o antes: cancelar a confirmação devolve tudo e
        // a sessão da oferta não contamina a próxima ativação.
        self.oferta_anterior = Some((
            self.perfil_atual.clone(),
            self.prioridade_selecionada(),
            self.marcados.clone(),
        ));
        self.oferta_estado = 1;
        self.selecionar_perfil(&oferta.perfil);
        self.marcados.insert(oferta.aplicativo.clone());
        for dep in dependencies_of(&oferta.aplicativo) {
            self.marcados.insert(dep.to_string());
        }
        // Não salva a marcação ainda: só vira perfil se ativar.
        self.aplicativo_sessao = Some(oferta.aplicativo.clone());
        self.prioridade_sessao = Some(oferta.prioridade.clone());
        if let Some(prioridade) = &oferta.prioridade {
            self.selecionar_prioridade(prioridade);
        }
        Ok(())
    }

    /// Caixinha do desconhecido marcado durante o foco foi
    /// marcada: só agora ele entra em fechar_manual e a
    /// vigilância pode fechar. Sem caixinha, fica pendente.
    pub fn confirmar_fechar_manual_pendentes(&mut self) -> Vec<String> {
        if self.transicao_bloqueia("confirmei o fechamento") {
            return Vec::new();
        }
        let confirmados: Vec<String> = self.fechar_manual_pendentes.iter().cloned().collect();
        for lower in &confirmados {
            self.protegidos_sessao.remove(lower);
            self.permitidos_sessao.remove(lower);
            self.fechar_manual.insert(lower.clone());
        }
        self.fechar_manual_pendentes.clear();
        if !confirmados.is_empty() {
            self.persistir_sessao_estado();
            self.enviar_config_trabalhador();
            self.registrar(&format!(
                "Confirmado: {} fecha durante o foco.",
                confirmados.join(", ")
            ));
        }
        confirmados
    }

    pub fn cancelar_fechar_manual_pendentes(&mut self) {
        for lower in self.fechar_manual_pendentes.iter() {
            self.protegidos_sessao.insert(lower.clone());
            self.permitidos_sessao.insert(lower.clone());
        }
        self.fechar_manual_pendentes.clear();
        self.persistir_sessao_estado();
        self.enviar_config_trabalhador();
    }

    /// Atualiza campos do estado.json sem apagar o resto
    /// (renomear perfil em uso durante o foco).
    pub(crate) fn atualizar_estado_json(&mut self, campos: &[(&str, Value)]) {
        if !self.foco_ativo {
            return;
        }
        let caminho = self.pasta_dados.join("estado.json");
        if let Some(mut estado) = ler_json_objeto(&caminho) {
            if let Some(obj) = estado.as_object_mut() {
                for (chave, valor) in campos {
                    obj.insert(chave.to_string(), valor.clone());
                }
            }
            if !gravar_json(&caminho, &estado) {
                self.registrar("Não consegui guardar o nome novo no estado do foco.");
            }
        }
    }

    fn restaurar_trabalhador_sync(&self) -> bool {
        let Some(tx) = &self.trabalhador else {
            return true;
        };
        let (confirmacao_tx, confirmacao_rx) = std::sync::mpsc::sync_channel(1);
        if tx
            .send(ComandoTrabalhador::RestaurarSync(confirmacao_tx))
            .is_err()
        {
            return false;
        }
        confirmacao_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or(false)
    }

    /// Desativa restaurando tudo de forma síncrona e conferida.
    /// Falha mantém foco e estado guardados e avisa sem mentir;
    /// dá para tentar desativar de novo.
    pub fn desativar_foco(&mut self) -> Result<(), String> {
        if !self.foco_ativo {
            return Ok(());
        }
        if self.transicao_foco {
            return Err("Já estou ativando ou desativando o foco; espere terminar.".into());
        }
        self.transicao_foco = true;
        let resultado = self.desativar_foco_interna();
        self.transicao_foco = false;
        resultado
    }

    fn desativar_foco_interna(&mut self) -> Result<(), String> {
        let mut falhas: Vec<String> = Vec::new();
        let caminho_estado_ini = self.pasta_dados.join("estado.json");
        let estado = match ler_json_objeto(&caminho_estado_ini) {
            Some(estado) => estado,
            None => {
                // Estado corrompido/ausente: não sei o que voltar
                // (energia, barra, quem relançar). Não registro
                // sucesso nem apago: foco continua e avisa.
                let aviso = "Não consegui ler o estado guardado do foco, então não desativei nem fingi que voltou tudo. O foco continua ativo; confira a pasta de dados e tente de novo.".to_string();
                self.registrar(&aviso);
                return Err(aviso);
            }
        };
        if !self.restaurar_trabalhador_sync() {
            falhas.push("voltar os aplicativos de fundo e as prioridades".into());
        }
        // Energia: só volta se o original era legível.
        let legivel = estado
            .get("previous_scheme_legivel")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(|| estado.get("previous_scheme").and_then(|v| v.as_str()).is_some());
        if legivel {
            if let Some(plano) = estado.get("previous_scheme").and_then(|v| v.as_str()) {
                if !modo_foco_win::definir_plano_energia(plano) {
                    falhas.push("voltar o plano de energia".into());
                }
            }
        }
        // Estado da leitura carregado até aqui: ausente apaga o
        // que a barra quieta escreveu, valor volta, ilegível
        // nunca é tocado.
        let barra_ok = match barra_de_json(&estado) {
            Some(BarraParaRestaurar::Estado(leitura)) => {
                modo_foco_win::restaurar_barra_tarefas_estado(&leitura)
            }
            Some(BarraParaRestaurar::Antigo(valores)) => {
                modo_foco_win::restaurar_barra_tarefas(&valores)
            }
            None => true,
        };
        // Barra recusada pelo Windows nao prende a desativacao:
        // o resto volta, quem fechou relanca e a falha e
        // declarada no fim, com onde conferir. Prender o foco
        // ativo repetindo a mesma escrita recusada foi o defeito
        // da v2.1.0.0 na maquina do dono.
        let barra_falhou = !barra_ok;
        for (identidade, nivel) in self.prioridades_originais.values() {
            if let Some(classe) = priority_level(nivel) {
                if let Some(original) = PrioridadeProcesso::de_valor(classe) {
                    let vivo = modo_foco_win::conferir_identidade(
                        identidade.pid, &identidade.lower, &identidade.path, identidade.criado_em);
                    if vivo
                        && !modo_foco_win::definir_prioridade_processo_identidade(
                            identidade.pid, original, &identidade.lower,
                            &identidade.path, identidade.criado_em)
                    {
                        falhas.push(format!("voltar a prioridade de {}", identidade.lower));
                    }
                }
            }
        }
        if !self.restaurar_config_antes_ligados() {
            falhas.push("voltar as configurações de antes do perfil ligado".into());
        }
        if !falhas.is_empty() {
            if barra_falhou {
                falhas.push("voltar a barra de tarefas".into());
            }
            let aviso = format!(
                "Não consegui voltar tudo: {}. O foco continua ativo; tente desativar de novo.",
                falhas.join(", "));
            self.registrar(&aviso);
            return Err(aviso);
        }
        // Antes de relançar, tira quem vai relançar do estado
        // guardado: se apagar o estado falhar depois, tentar de
        // novo não relança duplicado.
        {
            let mut estado_sem_relancar = estado.clone();
            if let Some(obj) = estado_sem_relancar.as_object_mut() {
                obj.insert("closed_paths".into(), json!([]));
            }
            if !gravar_json(&self.pasta_dados.join("estado.json"), &estado_sem_relancar) {
                let aviso = "Voltei as configurações, mas não consegui guardar a desativação, então não relancei nada ainda. O foco continua ativo; tente desativar de novo.".to_string();
                self.registrar(&aviso);
                return Err(aviso);
            }
        }
        // Relança quem fechou, do jeito que estava.
        let mut relancados_sem_janela: Vec<String> = Vec::new();
        let mut ja_relancados: BTreeSet<String> = BTreeSet::new();
        let mut nao_relancados: Vec<String> = Vec::new();
        let mut nao_relancados_declarados: Vec<String> = Vec::new();
        let preliminar = !estado_relanca(&estado);
        if preliminar {
            self.registrar(
                "O estado guardado era preliminar (a ativação não confirmou quem fechou), então não relancei nada para não duplicar aplicativo.",
            );
        }
        if let Some(caminhos) = estado
            .get("closed_paths")
            .and_then(|v| v.as_array())
            .filter(|_| !preliminar)
        {
            for item in caminhos {
                let (caminho, com_janela) = match item {
                    Value::String(c) => (c.as_str(), true),
                    _ => (
                        item.get("path").and_then(|v| v.as_str()).unwrap_or(""),
                        item.get("com_janela").and_then(|v| v.as_bool()).unwrap_or(true),
                    ),
                };
                if caminho.is_empty() {
                    nao_relancados_declarados
                        .push("um aplicativo sem caminho conhecido".to_string());
                    continue;
                }
                if !ja_relancados.insert(caminho.to_lowercase()) {
                    continue; // mesmo caminho duas vezes: uma só
                }
                let nome = caminho.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
                if let Some(motivo) = motivo_nao_relancar(&nome) {
                    nao_relancados_declarados.push(format!("{nome} ({motivo})"));
                    continue;
                }
                let pasta = Path::new(caminho).parent();
                if com_janela {
                    if !modo_foco_win::abrir_caminho(caminho, pasta) {
                        nao_relancados.push(nome.clone());
                    }
                } else {
                    let argumentos = argumentos_sem_janela(&nome);
                    // Pid do processo criado: esconde a janela
                    // dele (e dos descendentes), nunca a de cópia
                    // nova aberta pela pessoa com o mesmo nome.
                    let (abriu, pid_relancado) =
                        modo_foco_win::abrir_caminho_modo_com_pid(
                            caminho, pasta, argumentos, true);
                    if abriu {
                        relancados_sem_janela.push(nome.clone());
                        if let Some(raiz_pid) = pid_relancado {
                            // Criação capturada já, antes da
                            // thread: pid reusado no intervalo não
                            // vira "relançado".
                            let raiz_criado_inicial = modo_foco_win::listar_processos()
                                .iter()
                                .find(|p| p.pid == raiz_pid)
                                .and_then(|p| p.criado_em);
                            std::thread::spawn(move || {
                                let mut raiz_criado: Option<u64> = raiz_criado_inicial;
                                for _ in 0..25 {
                                    std::thread::sleep(Duration::from_millis(200));
                                    let processos = modo_foco_win::listar_processos();
                                    if raiz_criado.is_none() {
                                        raiz_criado = processos
                                            .iter()
                                            .find(|p| p.pid == raiz_pid)
                                            .and_then(|p| p.criado_em);
                                    }
                                    let pids = pids_da_arvore_relancada(
                                        &processos, raiz_pid, raiz_criado);
                                    modo_foco_win::esconder_janelas_dos_pids(&pids);
                                }
                            });
                        }
                        // Sem pid identificável (instância única
                        // recebeu o pedido): nada se esconde por
                        // nome, para não sumir janela da pessoa.
                    } else {
                        nao_relancados.push(nome.clone());
                    }
                }
            }
        }
        // Estado só sai depois de restaurar conferido.
        let caminho_estado = self.pasta_dados.join("estado.json");
        if caminho_estado.exists() && std::fs::remove_file(&caminho_estado).is_err() {
            let aviso = "Voltei tudo, mas não consegui concluir a desativação, então o foco continua ativo. Tente desativar de novo.".to_string();
            self.registrar(&aviso);
            return Err(aviso);
        }
        self.foco_ativo = false;
        self.foco_compartilhado
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.prioridades_originais.clear();
        self.permitidos_sessao.clear();
        self.aplicativo_sessao = None;
        self.prioridade_sessao = None;
        // Marcação manual expira ao desativar.
        self.fechar_manual.clear();
        self.fechar_manual_pendentes.clear();
        self.protegidos_sessao.clear();
        self.protegidos_instancias.clear();
        self.config_mudada_na_sessao.clear();
        self.desativar_pendente = None;
        self.limitados_status.clear();
        self.limitados_historico.clear();
        self.desistidos.clear();
        self.erro_limitador.clear();
        self.enviar_config_trabalhador();
        if barra_falhou {
            let aviso = aviso_barra_nao_voltou().to_string();
            self.erro_gravacao = Some(aviso.clone());
            self.registrar(&aviso);
        } else {
            self.registrar("Foco desativado: tudo voltou ao normal.");
        }
        if !relancados_sem_janela.is_empty() {
            self.registrar(&format!(
                "Reabri {} sem janela, do jeito que estava antes de fechar.",
                relancados_sem_janela.join(", ")));
        }
        if !nao_relancados_declarados.is_empty() {
            nao_relancados_declarados.sort();
            nao_relancados_declarados.dedup();
            self.registrar(&format!(
                "Não reabri {}: ele volta com o aplicativo principal ou abrindo na mão.",
                nao_relancados_declarados.join(", ")
            ));
        }
        if !nao_relancados.is_empty() {
            self.registrar(&format!(
                "Não consegui reabrir {}: o Windows recusou. Abra na mão.",
                nao_relancados.join(", ")));
        }
        Ok(())
    }
}

/// Pids da árvore relançada: a raiz (identidade conferida pela
/// hora de criação — pid reusado não entra) e os descendentes
/// com parentesco provado (pai criado antes do filho). Cópia
/// nova aberta pela pessoa não é descendente e não some junto.
pub(crate) fn pids_da_arvore_relancada(
    processos: &[modo_foco_win::Processo],
    raiz_pid: u32,
    raiz_criado: Option<u64>,
) -> HashSet<u32> {
    let mut dentro: HashSet<u32> = HashSet::new();
    let Some(raiz) = processos.iter().find(|p| p.pid == raiz_pid) else {
        return dentro;
    };
    if let Some(esperado) = raiz_criado {
        if raiz.criado_em != Some(esperado) {
            return dentro; // pid reusado: não é o relançado
        }
    }
    dentro.insert(raiz_pid);
    loop {
        let mut cresceu = false;
        for processo in processos {
            if dentro.contains(&processo.pid) || !dentro.contains(&processo.ppid) {
                continue;
            }
            let pai = processos.iter().find(|p| p.pid == processo.ppid);
            let parentesco = match (pai.and_then(|p| p.criado_em), processo.criado_em) {
                (Some(pai_criado), Some(filho_criado)) => {
                    pai_criado > 0 && filho_criado > 0 && pai_criado <= filho_criado
                }
                _ => false,
            };
            if parentesco {
                dentro.insert(processo.pid);
                cresceu = true;
            }
        }
        if !cresceu {
            return dentro;
        }
    }
}

/// Plano de ativação pronto para fechar fora da thread da janela.
pub struct PlanoAtivacao {
    para_fechar: Vec<Grupo>,
    processos: Vec<ProcessoCore>,
    permitidos: BTreeSet<String>,
    reabrir: bool,
    perfil: String,
    plano_anterior: Option<String>,
    barra_leitura: Option<LeituraBarraTarefas>,
    estado_preliminar: Value,
}

impl PlanoAtivacao {
    pub fn executar_fechamento(&self) -> Vec<Fechado> {
        // Pânico no fechamento não prende a ativação: tudo vira
        // não confirmado (registro honesto, sem relançar).
        let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fechar_grupos(&self.para_fechar, &self.processos)
        }));
        match resultado {
            Ok(fechados) => fechados,
            Err(_) => self
                .para_fechar
                .iter()
                .filter(|g| !g.is_webview)
                .map(|g| Fechado {
                    caminho: g.path.clone(),
                    nome: g.name.clone(),
                    lower: g.lower.clone(),
                    tinha_janela: g.has_window,
                    confirmado: false,
                })
                .collect(),
        }
    }
}

/// Fecha os grupos com educação: dono antes, WebView2 por último;
/// espera 3 segundos e encerra o que sobrou. Devolve quem fechou de
/// verdade, com se tinha janela visível (para relançar ao desativar
/// com janela só quem tinha janela; sem janela, só o processo).
pub(crate) fn fechar_grupos(grupos: &[Grupo], processos: &[ProcessoCore]) -> Vec<Fechado> {
    let foto: fn() -> Option<BTreeSet<u32>> = || {
        modo_foco_win::listar_processos_validado()
            .map(|lista| lista.into_iter().map(|p| p.pid).collect::<BTreeSet<u32>>())
    };
    fechar_grupos_com_foto(
        grupos,
        processos,
        foto,
        foto,
        Duration::from_secs(3),
        Duration::from_millis(500),
    )
}

/// Núcleo de `fechar_grupos` com as fotos injetadas: a foto
/// validada só é inválida fora do Windows, então teste que
/// depende dela tem que dizer a foto que quer provar, em vez de
/// presumir a máquina onde roda.
fn fechar_grupos_com_foto(
    grupos: &[Grupo],
    processos: &[ProcessoCore],
    foto_donos: impl FnOnce() -> Option<BTreeSet<u32>>,
    foto_webviews: impl FnOnce() -> Option<BTreeSet<u32>>,
    espera_donos: Duration,
    espera_webviews: Duration,
) -> Vec<Fechado> {
    let mut fechados: Vec<Fechado> = Vec::new();
    let (webviews, donos): (Vec<&Grupo>, Vec<&Grupo>) =
        grupos.iter().partition(|g| g.is_webview);
    // Dono possivelmente vivo (sobreviveu ou foto inválida):
    // WebView2 dele não fecha.
    let mut donos_possivelmente_vivos: BTreeSet<String> = BTreeSet::new();
    for grupo in &donos {
        for identidade in &grupo.identidades {
            modo_foco_win::fechar_educado_identidade(
                identidade.pid,
                &identidade.lower,
                &identidade.path,
                identidade.criado_em,
            );
        }
    }
    if !donos.is_empty() {
        std::thread::sleep(espera_donos);
    }
    // Foto inválida depois do fechamento educado: desconhecido,
    // não "fechou". Não encerra ninguém no escuro, não registra
    // fechado, não relança duplicado depois.
    let foto = foto_donos();
    match &foto {
        None => {
            for grupo in &donos {
                donos_possivelmente_vivos.insert(grupo.lower.clone());
                fechados.push(Fechado {
                    caminho: grupo.path.clone(),
                    nome: grupo.name.clone(),
                    lower: grupo.lower.clone(),
                    tinha_janela: grupo.has_window,
                    confirmado: fechamento_confirmado(false, false),
                });
            }
        }
        Some(vivos) => {
            for grupo in &donos {
                let mut sobrou = false;
                for identidade in &grupo.identidades {
                    if vivos.contains(&identidade.pid) {
                        let encerrou = modo_foco_win::encerrar_identidade(
                            identidade.pid,
                            &identidade.lower,
                            &identidade.path,
                            identidade.criado_em,
                        );
                        if !encerrou
                            && modo_foco_win::conferir_identidade(
                                identidade.pid,
                                &identidade.lower,
                                &identidade.path,
                                identidade.criado_em,
                            )
                        {
                            sobrou = true;
                        }
                    }
                }
                if sobrou {
                    donos_possivelmente_vivos.insert(grupo.lower.clone());
                } else {
                    // Sem caminho conhecido também registra: o
                    // concluir declara que não reabre sozinho.
                    fechados.push(Fechado {
                        caminho: grupo.path.clone(),
                        nome: grupo.name.clone(),
                        lower: grupo.lower.clone(),
                        tinha_janela: grupo.has_window,
                        confirmado: fechamento_confirmado(true, sobrou),
                    });
                }
            }
        }
    }
    // WebView2: órfão fecha sozinho; com dono, só se o dono
    // fechou confirmado.
    let mut webviews_para_fechar: Vec<&Grupo> = Vec::new();
    for grupo in &webviews {
        if !grupo.orphan && donos_possivelmente_vivos.contains(&grupo.owner) {
            continue;
        }
        webviews_para_fechar.push(grupo);
        for identidade in &grupo.identidades {
            modo_foco_win::fechar_educado_identidade(
                identidade.pid,
                &identidade.lower,
                &identidade.path,
                identidade.criado_em,
            );
        }
    }
    if !webviews_para_fechar.is_empty() {
        std::thread::sleep(espera_webviews);
        // Foto inválida aqui: só encerra órfã (identidade
        // conferida no handle); com dono, dono já confirmado
        // fechado na foto anterior ou a órfã não tem dono.
        let vivos = foto_webviews();
        for grupo in &webviews_para_fechar {
            for identidade in &grupo.identidades {
                let vivo = match &vivos {
                    Some(vivos) => vivos.contains(&identidade.pid),
                    None => grupo.orphan,
                };
                if vivo {
                    modo_foco_win::encerrar_identidade(
                        identidade.pid,
                        &identidade.lower,
                        &identidade.path,
                        identidade.criado_em,
                    );
                }
            }
        }
    }
    let _ = processos;
    fechados
}

/// Decisão pós-fechamento: foto inválida nunca confirma
/// fechamento, e quem sobrou vivo também não.
pub(crate) fn fechamento_confirmado(foto_valida: bool, sobrou_vivo: bool) -> bool {
    foto_valida && !sobrou_vivo
}

#[cfg(test)]
mod testes_confirmacao {
    use super::*;

    fn item(nome: &str, aviso: Option<&str>, desconhecido: bool) -> ItemFechar {
        ItemFechar {
            nome: nome.to_string(),
            com_dono: false,
            orfa: false,
            aviso_forte: aviso.map(|a| a.to_string()),
            lower: format!("{}.exe", nome.to_lowercase()),
            desconhecido,
            instancias: Vec::new(),
        }
    }

    #[test]
    fn desconhecido_so_aparece_marcado_e_bloqueia_sem_marcar() {
        // Sem desconhecido marcado: nenhuma caixinha, ativa direto.
        let sem = ConfirmacaoAtivacao::montar(&[item("Discord", None, false)]);
        assert!(sem.desconhecidos.is_empty());
        assert!(sem.caixinhas_obrigatorias().is_empty());
        assert!(sem.pode_ativar(&[]));

        // Desconhecido marcado: seção própria e caixinha obrigatória.
        let com = ConfirmacaoAtivacao::montar(&[
            item("Discord", None, false),
            item("coisa.exe", None, true),
        ]);
        assert_eq!(com.comuns, ["Discord"]);
        assert_eq!(com.desconhecidos, ["coisa.exe"]);
        assert_eq!(com.caixinhas_obrigatorias(), [CAIXA_DESCONHECIDOS]);
        assert_eq!(TITULO_DESCONHECIDOS, "Atenção — aplicativos desconhecidos marcados");
        assert_eq!(
            TEXTO_DESCONHECIDOS,
            "Não sei o que são nem se são seguros. Fechar pode interromper trabalho ou serviço que você usa."
        );
        // Sem marcar, Ativar foco não conclui; marcando, libera.
        assert!(!com.pode_ativar(&[]));
        assert!(!com.pode_ativar(&[false]));
        assert_eq!(com.primeira_nao_marcada(&[false]), Some(0));
        assert!(com.pode_ativar(&[true]));
    }

    #[test]
    fn aviso_forte_e_desconhecido_sao_duas_caixinhas_independentes() {
        let confirmacao = ConfirmacaoAtivacao::montar(&[
            item("Docker", Some("containers param junto"), false),
            item("coisa.exe", None, true),
        ]);
        assert_eq!(
            confirmacao.caixinhas_obrigatorias(),
            [CAIXA_AVISO_FORTE, CAIXA_DESCONHECIDOS]
        );
        assert_eq!(
            TITULO_AVISO_FORTE,
            "Atenção — fechar estes pode interromper o que está rodando:"
        );
        // Uma marcada só não libera; o foco vai para a que falta.
        assert!(!confirmacao.pode_ativar(&[true, false]));
        assert_eq!(confirmacao.primeira_nao_marcada(&[true, false]), Some(1));
        assert!(!confirmacao.pode_ativar(&[false, true]));
        assert_eq!(confirmacao.primeira_nao_marcada(&[false, true]), Some(0));
        assert!(confirmacao.pode_ativar(&[true, true]));
        assert_eq!(confirmacao.linhas_avisos(), ["Docker — containers param junto"]);
    }

    #[test]
    fn lista_cortada_diz_quantos_faltam_e_o_total() {
        let itens: Vec<ItemFechar> = (0..28)
            .map(|i| item(&format!("app{i}.exe"), None, true))
            .collect();
        let confirmacao = ConfirmacaoAtivacao::montar(&itens);
        let linhas = confirmacao.linhas_desconhecidos();
        assert_eq!(linhas.len(), 26);
        assert_eq!(linhas[25], "... e mais 3 (28 no total)");
    }
    #[test]
    fn foto_invalida_pos_fechamento_nao_confirma() {
        assert!(!fechamento_confirmado(false, false));
        assert!(!fechamento_confirmado(true, true));
        assert!(fechamento_confirmado(true, false));
        // Foto inválida injetada: dono vira não confirmado,
        // nunca "fechou" — no Windows a foto real é válida,
        // então presumir a máquina provava o contrário lá.
        let grupo = Grupo {
            name: "Discord".to_string(),
            lower: "discord.exe".to_string(),
            path: "C:\\Apps\\discord.exe".to_string(),
            has_window: true,
            ..Default::default()
        };
        let webview = Grupo {
            name: "WebView2 do Discord".to_string(),
            lower: "webview2:discord.exe".to_string(),
            is_webview: true,
            owner: "discord.exe".to_string(),
            orphan: false,
            ..Default::default()
        };
        let fechados = fechar_grupos_com_foto(
            &[grupo, webview],
            &[],
            || None,
            || None,
            Duration::ZERO,
            Duration::ZERO,
        );
        assert_eq!(fechados.len(), 1);
        assert!(!fechados[0].confirmado, "desconhecido, não fechado");
    }

    #[test]
    fn esconder_relancado_so_arvore_do_pid_criado() {
        let proc = |pid: u32, ppid: u32, nome: &str, criado: u64| modo_foco_win::Processo {
            pid,
            ppid,
            nome: nome.to_string(),
            caminho: format!("C:\\Apps\\{nome}"),
            sessao: Some(1),
            sistema: Some(false),
            linha_comando: String::new(),
            memoria_mb: 0.0,
            cpu_segundos: None,
            criado_em: Some(criado),
            servico: Some(false),
        };
        let processos = vec![
            proc(10, 1, "discord.exe", 100),      // relançado
            proc(11, 10, "discord.exe", 200),     // ajudante dele
            proc(12, 11, "ajudante.exe", 300),    // neto
            proc(20, 1, "discord.exe", 400),      // cópia da pessoa
            proc(21, 99, "discord.exe", 50),      // filho de pai morto
        ];
        let pids = pids_da_arvore_relancada(&processos, 10, Some(100));
        assert_eq!(pids, [10, 11, 12].into_iter().collect::<HashSet<u32>>());
        // Pid reusado (outra criação): nada se esconde.
        assert!(pids_da_arvore_relancada(&processos, 10, Some(999)).is_empty());
        assert!(pids_da_arvore_relancada(&processos, 77, None).is_empty());
    }

    #[test]
    fn barra_estado_carrega_ausente_valor_ilegivel() {
        let leitura = LeituraBarraTarefas {
            pesquisa: EstadoValorBarra::Ausente,
            widgets: EstadoValorBarra::Ilegivel,
        };
        let estado = json!({"taskbar_before": barra_para_json(Some(&leitura))});
        match barra_de_json(&estado) {
            Some(BarraParaRestaurar::Estado(lida)) => assert_eq!(lida, leitura),
            _ => panic!("formato novo tinha que voltar como estado"),
        }
        // Valor volta; valor torto (acima de u32) vira ilegível.
        let estado = json!({"taskbar_before": {
            "SearchboxTaskbarMode": {"estado": "valor", "valor": 1},
            "TaskbarDa": {"estado": "valor", "valor": 4294967296u64},
        }});
        match barra_de_json(&estado) {
            Some(BarraParaRestaurar::Estado(lida)) => {
                assert_eq!(lida.pesquisa, EstadoValorBarra::Valor(1));
                assert_eq!(lida.widgets, EstadoValorBarra::Ilegivel);
            }
            _ => panic!("valor tinha que voltar como estado"),
        }
        // Sem leitura na ativação: ilegível dos dois lados, a
        // restauração não toca em nada.
        let estado = json!({"taskbar_before": barra_para_json(None)});
        match barra_de_json(&estado) {
            Some(BarraParaRestaurar::Estado(lida)) => {
                assert_eq!(lida.pesquisa, EstadoValorBarra::Ilegivel);
                assert_eq!(lida.widgets, EstadoValorBarra::Ilegivel);
            }
            _ => panic!("sem leitura tinha que ser ilegível"),
        }
        // Formato antigo do Python: número restaura, null não.
        let estado = json!({"taskbar_before": {"SearchboxTaskbarMode": 2, "TaskbarDa": null}});
        match barra_de_json(&estado) {
            Some(BarraParaRestaurar::Antigo(valores)) => {
                assert_eq!(valores.pesquisa, Some(2));
                assert_eq!(valores.widgets, None);
            }
            _ => panic!("formato antigo tinha que ser antigo"),
        }
        assert!(barra_de_json(&json!({})).is_none());
        // O caso da v2.1.0.0: antes 0 e 0, restaurar nao pode
        // prender a desativacao; o aviso declara sem beco.
        let estado = json!({"taskbar_before": {
            "SearchboxTaskbarMode": {"estado": "valor", "valor": 0},
            "TaskbarDa": {"estado": "valor", "valor": 0},
        }});
        match barra_de_json(&estado) {
            Some(BarraParaRestaurar::Estado(lida)) => {
                assert_eq!(lida.pesquisa, EstadoValorBarra::Valor(0));
                assert_eq!(lida.widgets, EstadoValorBarra::Valor(0));
            }
            _ => panic!("0 e 0 tinha que voltar como estado"),
        }
        let aviso = aviso_barra_nao_voltou();
        assert!(aviso.contains("Foco desativado"), "{aviso}");
        assert!(aviso.contains("barra de tarefas"), "{aviso}");
        assert!(!aviso.contains("continua ativo"), "{aviso}");
    }

    #[test]
    fn concluir_perfil_morto_e_nao_confirmado_sem_erro() {
        let (mut ponte, base) = crate::ponte::ponte_teste("concluir-morto");
        ponte.transicao_foco = true;
        let plano = PlanoAtivacao {
            para_fechar: Vec::new(),
            processos: Vec::new(),
            permitidos: BTreeSet::new(),
            reabrir: true,
            perfil: "Morto".to_string(),
            plano_anterior: None,
            barra_leitura: None,
            estado_preliminar: json!({"closed_paths": []}),
        };
        let fechados = vec![Fechado {
            caminho: "C:\\Apps\\discord.exe".to_string(),
            nome: "Discord".to_string(),
            lower: "discord.exe".to_string(),
            tinha_janela: true,
            confirmado: false,
        }];
        // Foco ativa sem erro; perfil morto não grava; não
        // confirmado não entra no registro de fechados.
        ponte.concluir_ativacao(plano, fechados).unwrap();
        assert!(ponte.foco_ativo);
        assert_eq!(ponte.perfil_em_uso, "Jogo");
        let estado = std::fs::read_to_string(ponte.pasta_dados.join("estado.json")).unwrap();
        assert!(!estado.contains("Morto"), "{estado}");
        assert!(!estado.contains("discord.exe"), "sem relançar duplicado: {estado}");
        assert!(ponte.registro.iter().any(|r| r.contains("Não consegui confirmar")));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn preliminar_nao_relanca_e_protecao_persiste_na_sessao() {
        assert!(!estado_relanca(&json!({"preliminar": true, "closed_paths": [1]})));
        assert!(estado_relanca(&json!({"preliminar": false})));
        assert!(estado_relanca(&json!({})), "estado antigo sem marca relança");
        let (mut ponte, base) = crate::ponte::ponte_teste("preliminar-persiste");
        ponte.foco_ativo = true;
        ponte.sessao_foco = 3;
        // Estado preliminar com caminho planejado: desativar não
        // relança duplicado a partir dele.
        std::fs::write(
            ponte.pasta_dados.join("estado.json"),
            "{\"preliminar\":true,\"closed_paths\":[{\"path\":\"C:\\\\Apps\\\\chrome.exe\",\"com_janela\":true}]}",
        )
        .unwrap();
        // Proteção de sessão persiste na hora no estado.json.
        ponte.fechar_manual.insert("coisa.exe".to_string());
        ponte.aplicar_negado_valvula("coisa.exe");
        let estado = std::fs::read_to_string(ponte.pasta_dados.join("estado.json")).unwrap();
        assert!(estado.contains("protegidos_sessao"), "{estado}");
        assert!(estado.contains("coisa.exe"), "{estado}");
        ponte.desativar_foco().unwrap();
        assert!(
            !ponte.registro.iter().any(|r| r.contains("Não consegui reabrir")),
            "preliminar não relança: {:?}",
            ponte.registro
        );
        assert!(
            ponte.registro.iter().any(|r| r.contains("preliminar")),
            "declarado no registro: {:?}",
            ponte.registro
        );
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn instancia_nova_durante_dialogo_nao_fecha_e_nivel_do_perfil_manda() {
        let id = |pid: u32, criado: u64| modo_foco_core::types::IdentidadeProcesso {
            pid,
            lower: "chrome.exe".to_string(),
            path: "C:\\Apps\\chrome.exe".to_string(),
            criado_em: Some(criado),
        };
        let grupo = Grupo {
            lower: "chrome.exe".to_string(),
            pids: vec![1, 2],
            identidades: vec![id(1, 100), id(2, 200)],
            ..Default::default()
        };
        let confirmadas: BTreeMap<String, BTreeSet<String>> = [(
            "chrome.exe".to_string(),
            [id(1, 100).chave()].into_iter().collect(),
        )]
        .into_iter()
        .collect();
        let mut protegidas = BTreeSet::new();
        let filtrado =
            filtrar_instancias_confirmadas(&grupo, Some(&confirmadas), &mut protegidas)
                .unwrap();
        assert_eq!(filtrado.pids, [1], "só a instância confirmada");
        assert!(protegidas.contains(&id(2, 200).chave()));
        let niveis: BTreeMap<String, String> =
            [("bf4.exe".to_string(), "Baixa".to_string())].into_iter().collect();
        assert_eq!(nivel_ao_concluir(&niveis, "bf4.exe"), PrioridadeProcesso::Baixa);
        assert_eq!(nivel_ao_concluir(&niveis, "steam.exe"), PrioridadeProcesso::Alta);
    }

}

/// Só as instâncias confirmadas fecham; cópia nova do mesmo
/// executável fica protegida na sessão.
pub(crate) fn filtrar_instancias_confirmadas(
    grupo: &Grupo,
    confirmadas: Option<&BTreeMap<String, BTreeSet<String>>>,
    protegidas: &mut BTreeSet<String>,
) -> Option<Grupo> {
    let Some(mapa) = confirmadas else {
        return Some(grupo.clone());
    };
    let Some(instancias) = mapa.get(&grupo.lower) else {
        return Some(grupo.clone());
    };
    let mut filtrado = grupo.clone();
    filtrado.identidades.retain(|id| {
        if instancias.contains(&id.chave()) {
            true
        } else {
            protegidas.insert(id.chave());
            false
        }
    });
    filtrado.pids = filtrado.identidades.iter().map(|id| id.pid).collect();
    if filtrado.identidades.is_empty() {
        None
    } else {
        Some(filtrado)
    }
}

/// Ao concluir, nível do perfil de prioridade manda; Alta só
/// para quem não tem nível no perfil.
pub(crate) fn nivel_ao_concluir(
    niveis: &BTreeMap<String, String>,
    lower: &str,
) -> PrioridadeProcesso {
    niveis
        .get(lower)
        .and_then(|n| priority_level(n))
        .and_then(PrioridadeProcesso::de_valor)
        .unwrap_or(PrioridadeProcesso::Alta)
}


/// Nome do nível de prioridade como o perfil salva.
pub(crate) fn nome_nivel_prioridade(nivel: PrioridadeProcesso) -> &'static str {
    match nivel {
        PrioridadeProcesso::TempoReal => "Tempo real",
        PrioridadeProcesso::Alta => "Alta",
        PrioridadeProcesso::AcimaDoNormal => "Acima do normal",
        PrioridadeProcesso::Normal => "Normal",
        PrioridadeProcesso::AbaixoDoNormal => "Abaixo do normal",
        PrioridadeProcesso::Baixa => "Baixa",
    }
}

/// Estado preliminar nunca relança: quem relança é só o estado
/// final gravado depois do fechamento confirmado.
pub(crate) fn estado_relanca(estado: &Value) -> bool {
    !estado
        .get("preliminar")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}
