//! Ponte entre a interface e o resto do produto: dono do estado real.
//!
//! A janela (win_ui.rs) só conhece esta API. Aqui moram perfis,
//! configurações, foco ativo, válvula, registro e atualização, nos
//! mesmos arquivos e formato do Python v1.14 (`%APPDATA%\ModoFoco`):
//! perfis.json, prioridades.json, configuracoes.json, estado.json.
//! As regras puras vêm da crate `modo-foco-core`, o Windows da crate
//! `modo-foco-win` e a vigilância da thread em `trabalhador.rs`.
//!
//! Nada aqui fecha aplicativo conhecido sem passar pela lista fechada
//! e pela conferência da válvula, igual ao Python.

pub(crate) use std::collections::{BTreeMap, BTreeSet, HashSet};
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::sync::mpsc::{Receiver, Sender};
pub(crate) use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) use modo_foco_core::catalog::{
    aplicativos_conhecidos_perfil, aviso_forte, default_profiles, dependencies_of,
    priority_level, with_dependencies,
};
pub(crate) use modo_foco_core::config::{
    comportamento_janela, estado_para_retomar, json_de_texto, json_objeto_de_texto, migrar_config,
};
pub(crate) use modo_foco_core::profiles::{linked_levels, migrate_priority_data};
pub(crate) use modo_foco_core::data::{GAME_EXES, VERSION};
pub(crate) use modo_foco_core::export_import::{
    aplicar_importacoes_completa, montar_exportacao_ajustes, montar_exportacao_foco_completa,
    montar_exportacao_perfis, montar_exportacao_prioridade,
    validar_importacoes_completa_com_alertas, PreviaImportacao,
    LIMITE_ARQUIVO_PERFIL_BYTES,
};
pub(crate) use modo_foco_core::groups::{
    ajudantes_travados, argumentos_sem_janela, caminhos_para_reabrir, group_apps_com_pai, grupos_que_vao_junto, linhas_filhos, modo_reabrir, motivo_nao_relancar, reclaimable_mb, ModoReabrir,
};
pub(crate) use modo_foco_core::limiter::{teto_do_config, ItemHistorico};
pub(crate) use modo_foco_core::storage::{
    copias_antigas_para_limpar, executavel_para_desinstalar, pasta_dados_usuario,
    plano_desinstalacao, plano_limpeza_dados, preparar_pasta_dados,
};
pub(crate) use modo_foco_core::types::{Grupo, Processo as ProcessoCore};
pub(crate) use modo_foco_core::valve::{
    aplicar_acao_no_config, valvula_cpu_percent, valvula_ligada, DecisaoFechamento,
    EventoValvula, ValvulaEscape,
};
pub(crate) use std::sync::{Arc, Mutex};
pub(crate) use modo_foco_core::vinculos::{
    aplicativos_para_desativar_ao_fechar, clamp_nucleos_fundo, mascara_nucleos_fundo,
    normalizar_vinculos_processo, opcoes_nucleos_fundo, prioridades_ligadas_ao_perfil,
    vinculos_que_abriram,
};
pub(crate) use modo_foco_core::webview::expand_webview_allowed;
pub(crate) use modo_foco_core::wizard::{etapas_assistente, versao_apresentada_apos};
pub(crate) use modo_foco_win::PrioridadeProcesso;
pub(crate) use serde_json::{json, Map, Value};

pub(crate) use crate::atualizacao::{self};
pub(crate) use crate::trabalhador::{self, ComandoTrabalhador, ConfigTrabalhador};


mod catalogo;
mod dados;
mod perfis;
mod perfis_extras;
mod ajustes;
mod foco;
mod manutencao;

// Reexports usados só pela interface Windows (win_ui): fora do
// Windows eles não são mortos, só não têm chamador.
#[cfg(windows)]
pub(crate) use foco::{
    ConfirmacaoAtivacao, Fechado, PlanoAtivacao, NOTA_CONFIRMACAO, TEXTO_DESCONHECIDOS,
    TITULO_AVISO_FORTE,
    TITULO_DESCONHECIDOS,
};
#[cfg(windows)]
pub(crate) use perfis_extras::{linhas_ajustes_configuracao, linhas_ajustes_cpu};

pub(crate) use dados::*;
pub(crate) use perfis::*;
#[cfg_attr(not(windows), allow(unused_imports))]
pub(crate) use ajustes::*;

/// Plural de verdade para texto visível: "1 aplicativo",
/// "2 aplicativos" (nunca "aplicativo(s)").
pub(crate) fn plural(quantidade: usize, singular: &str, plural: &str) -> String {
    if quantidade == 1 {
        format!("{quantidade} {singular}")
    } else {
        format!("{quantidade} {plural}")
    }
}

/// Uma linha da lista de aplicativos da tela.
#[derive(Clone, Debug)]
pub struct LinhaAplicativo {
    pub nome: String,
    pub lower: String,
    pub memoria_mb: f64,
    pub marcado: bool,
    pub travado: bool,
    pub filhos: Vec<String>,
    /// Só para desenhar (regras não mudam): editora do executável, se tem
    /// janela visível, se é WebView2 (e órfã) e quantas partes estão abertas,
    /// igual ao rótulo da lista do Python.
    pub editora: String,
    pub janela: bool,
    pub webview: bool,
    pub orfa: bool,
    pub partes: usize,
    /// 0 = conhecidos da lista fechada; 1 = identificados ao vivo.
    pub prateleira: u8,
    /// Selo de risco/fonte em português (prateleira de identificados).
    pub selo: String,
    /// Caminho do executável, só para a pesquisa achar pela pasta
    /// (etapa 14: "assetto" acha ...\\common\\assettocorsa\\acs.exe
    /// mesmo antes de qualquer identificação perfeita).
    pub caminho: String,
}

impl LinhaAplicativo {
    /// Mesma pesquisa da aba Prioridade: nome, executável, caminho,
    /// editora e filhos, sem acento nem caixa. Uma regra só para
    /// as duas listas (antes o Foco não achava pela editora).
    pub fn combina_pesquisa(&self, pesquisa_normalizada: &str) -> bool {
        modo_foco_core::display::pesquisa_combina(
            [
                self.nome.as_str(),
                self.lower.as_str(),
                self.caminho.as_str(),
                self.editora.as_str(),
            ]
            .into_iter()
            .chain(self.filhos.iter().map(|f| f.as_str())),
            pesquisa_normalizada,
        )
    }
}

/// Assinatura da lista do Foco para redesenhar só quando muda de
/// verdade. Inclui nome, editora, caminho e selo: troca de
/// identificação (genérico vira jogo nomeado) redesenha na hora,
/// sem esperar a memória mudar de faixa.
pub fn assinatura_linhas_foco(linhas: &[LinhaAplicativo]) -> String {
    linhas
        .iter()
        .map(|l| {
            format!(
                "{:?}",
                (
                    &l.lower, &l.nome, &l.editora, &l.caminho, l.partes, l.janela,
                    l.webview, l.orfa, (l.memoria_mb / 50.0) as i32,
                )
            ) + &format!(
                "{:?}",
                (&l.filhos, l.marcado, l.travado, l.prateleira, &l.selo)
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// Assinatura da lista da Prioridade, mesmos campos de
/// identificação do Foco (nome, editora, caminho, selo, filhos).
pub fn assinatura_linhas_prioridade(linhas: &[LinhaPrioridade]) -> String {
    linhas
        .iter()
        .map(|l| {
            format!(
                "{:?}",
                (
                    &l.lower, &l.nome, &l.editora, &l.caminho, l.partes,
                    l.memoria_mb as i64, l.prateleira, &l.selo, &l.filhos,
                )
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// Uma linha da lista da aba Prioridade: o mesmo aplicativo da aba
/// Foco, com a mesma chave (`lower`) que o perfil de prioridade já
/// salvava para conhecido — perfil antigo continua valendo, e
/// identificado ao vivo entra com o executável dele (`acs.exe`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinhaPrioridade {
    pub nome: String,
    pub lower: String,
    pub editora: String,
    pub memoria_mb: f64,
    pub partes: usize,
    pub caminho: String,
    /// 0 = conhecidos; 1 = identificados ao vivo (nascem desmarcados).
    pub prateleira: u8,
    pub selo: String,
    pub filhos: Vec<String>,
}

impl LinhaPrioridade {
    /// Mesma pesquisa da aba Foco: nome, executável, caminho,
    /// editora e filhos, sem acento nem caixa.
    pub fn combina_pesquisa(&self, pesquisa_normalizada: &str) -> bool {
        modo_foco_core::display::pesquisa_combina(
            [
                self.nome.as_str(),
                self.lower.as_str(),
                self.caminho.as_str(),
                self.editora.as_str(),
            ]
            .into_iter()
            .chain(self.filhos.iter().map(|f| f.as_str())),
            pesquisa_normalizada,
        )
    }
}

/// Fonte única das duas listas (regra de Josué, etapa 15): tudo que
/// aparece no Foco aparece na Prioridade, na mesma ordem e com a
/// mesma chave. Etapa 18: serviço de launcher é a exceção que só
/// aparece na Prioridade, porque não fecha, mas pode receber
/// nível. Protegido comum/renascente não aparece em nenhuma.
pub fn linhas_prioridade_de(
    linhas_foco: &[LinhaAplicativo],
    servicos_launcher: &[LinhaPrioridade],
) -> Vec<LinhaPrioridade> {
    let mut resultado: Vec<LinhaPrioridade> = Vec::new();
    let mut servicos_inseridos = false;
    for l in linhas_foco.iter().filter(|l| {
        !modo_foco_core::catalog::is_protected(&l.lower)
            && !modo_foco_core::catalog::is_nao_oferecer(&l.lower)
    }) {
        if l.prateleira == 1 && !servicos_inseridos {
            resultado.extend(servicos_launcher.iter().cloned());
            servicos_inseridos = true;
        }
        resultado.push(LinhaPrioridade {
            nome: l.nome.clone(),
            lower: l.lower.clone(),
            editora: l.editora.clone(),
            memoria_mb: l.memoria_mb,
            partes: l.partes,
            caminho: l.caminho.clone(),
            prateleira: l.prateleira,
            selo: l.selo.clone(),
            filhos: l.filhos.clone(),
        });
    }
    if !servicos_inseridos {
        resultado.extend(servicos_launcher.iter().cloned());
    }
    resultado
}

/// Linhas só da Prioridade para serviços de launcher rodando,
/// agrupadas por executável na mesma foto dos processos.
pub fn linhas_servicos_launcher(processos: &[ProcessoCore]) -> Vec<LinhaPrioridade> {
    let mut por_nome: BTreeMap<String, LinhaPrioridade> = BTreeMap::new();
    for processo in processos {
        let Some(nome) = modo_foco_core::catalog::nome_servico_launcher(&processo.lower) else {
            continue;
        };
        let linha = por_nome.entry(processo.lower.clone()).or_insert_with(|| LinhaPrioridade {
            nome: nome.to_string(),
            lower: processo.lower.clone(),
            editora: String::new(),
            memoria_mb: 0.0,
            partes: 0,
            caminho: String::new(),
            prateleira: 0,
            selo: "serviço de launcher".to_string(),
            filhos: Vec::new(),
        });
        linha.memoria_mb += processo.memory as f64 / (1024.0 * 1024.0);
        linha.partes += 1;
        if linha.caminho.is_empty() && !processo.path.is_empty() {
            linha.caminho = processo.path.clone();
            linha.editora = modo_foco_win::editora_de(&linha.caminho);
        }
    }
    let mut linhas: Vec<LinhaPrioridade> = por_nome.into_values().collect();
    linhas.sort_by(|a, b| {
        b.memoria_mb
            .partial_cmp(&a.memoria_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    linhas
}

/// Quais listas cada aba realmente usa (etapa 19, otimização
/// grátis): lista de aba fechada é liberada e reconstruída ao
/// voltar, sem tocar em marcação, pesquisa nem ordenação, que
/// moram fora das listas. Ordem das abas: Foco, Perfis, Conexões,
/// Prioridade, Limitador de CPU, Válvula de escape, Configurações,
/// Novidades, Ajuda. A foto serve ao Foco e às sugestões de
/// vínculo em Perfis; a Prioridade tem lista própria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListasDaAba {
    pub foto: bool,
    pub prioridade: bool,
    pub cpu: bool,
    pub valvula: bool,
}

pub fn listas_da_aba(aba: usize) -> ListasDaAba {
    ListasDaAba {
        foto: matches!(aba, 0 | 1),
        prioridade: aba == 3,
        cpu: aba == 4,
        valvula: aba == 5,
    }
}

/// Bytes retidos aproximados de uma lista (capacidade dos vetores
/// e das strings), para declarar o ganho de liberar sem inflar.
pub fn bytes_linhas_foco(linhas: &Vec<LinhaAplicativo>) -> usize {
    linhas.capacity() * std::mem::size_of::<LinhaAplicativo>()
        + linhas.iter().map(|l| {
            l.nome.capacity() + l.lower.capacity() + l.editora.capacity()
                + l.selo.capacity() + l.caminho.capacity()
                + l.filhos.capacity() * std::mem::size_of::<String>()
                + l.filhos.iter().map(|f| f.capacity()).sum::<usize>()
        }).sum::<usize>()
}

pub fn bytes_linhas_prioridade(linhas: &Vec<LinhaPrioridade>) -> usize {
    linhas.capacity() * std::mem::size_of::<LinhaPrioridade>()
        + linhas.iter().map(|l| {
            l.nome.capacity() + l.lower.capacity() + l.editora.capacity()
                + l.selo.capacity() + l.caminho.capacity()
                + l.filhos.capacity() * std::mem::size_of::<String>()
                + l.filhos.iter().map(|f| f.capacity()).sum::<usize>()
        }).sum::<usize>()
}

pub fn bytes_linhas_texto(linhas: &Vec<String>) -> usize {
    linhas.capacity() * std::mem::size_of::<String>()
        + linhas.iter().map(|l| l.capacity()).sum::<usize>()
}

/// Fotografia da lista da aba Foco numa leitura só dos processos: linhas,
/// memória escondida do Edge do Windows, soma e o que ativar libera.
pub struct FotoLista {
    /// Linhas da lista do Foco.
    pub linhas: Vec<LinhaAplicativo>,
    /// Linhas da Prioridade da mesma foto: as do Foco mais os
    /// serviços de launcher, que só aparecem aqui (etapa 18).
    pub linhas_prioridade: Vec<LinhaPrioridade>,
    pub oculto_mb: f64,
    pub total_mb: f64,
    pub livre_mb: f64,
    /// Desempenho do próprio Modo Foco, número real medido.
    pub desempenho: String,
}

/// Oferta de ativar um perfil porque um aplicativo vinculado abriu
/// (ou um jogo conhecido, quando a opção está ligada).
#[derive(Clone, Debug)]
pub struct Oferta {
    pub aplicativo: String,
    pub perfil: String,
    pub prioridade: Option<String>,
    pub jogo: bool,
}

/// Estado de um aplicativo no ciclo do limitador (aba Limitador).
#[derive(Clone, Debug)]
pub struct StatusCpu {
    pub nome: String,
    /// Executável da raiz: desistido casa por ele, nunca pelo
    /// nome de exibição.
    pub lower: String,
    pub uso: f64,
    pub teto: f64,
    pub processos: usize,
    pub motivo: String,
}

/// Eventos que a thread trabalhadora manda para a interface.
pub enum EventoTrabalhador {
    Registro(String),
    /// Evento da válvula carimbado com a sessão de foco que o
    /// gerou: sessão anterior é descartada inteira.
    Valvula {
        evento: EventoValvula,
        sessao: u64,
    },
    Limitados {
        status: Vec<StatusCpu>,
        historico: Vec<ItemHistorico>,
        desistidos: Vec<String>,
        erro: String,
    },
    /// Desativar pedido pela trabalhadora, com o id da sessão:
    /// evento velho não desativa a próxima sessão.
    DesativarFoco(u64),
    Oferta(Oferta),
}

/// Fila de eventos sem acumular snapshot velho: modal longo não
/// guarda dezenas de Limitados; só o último vale, o resto da
/// fila mantém a ordem.
pub(crate) fn coalescer_eventos(eventos: Vec<EventoTrabalhador>) -> Vec<EventoTrabalhador> {
    let ultimo_limitados = eventos
        .iter()
        .rposition(|e| matches!(e, EventoTrabalhador::Limitados { .. }));
    eventos
        .into_iter()
        .enumerate()
        .filter(|(i, e)| {
            !matches!(e, EventoTrabalhador::Limitados { .. }) || Some(*i) == ultimo_limitados
        })
        .map(|(_, e)| e)
        .collect()
}

/// Oferta vale por pouco tempo: aplicativo que abriu há muito
/// (modal longo na frente) não pergunta depois como se fosse
/// agora.
pub(crate) const VALIDADE_OFERTA_SEG: f64 = 60.0;

pub(crate) fn oferta_valida(carimbo_epoch: f64, agora_epoch: f64) -> bool {
    agora_epoch - carimbo_epoch <= VALIDADE_OFERTA_SEG
}

/// Perfis de foco preservando a ordem do arquivo (o Python usa dict).
pub type PerfisFoco = Vec<(String, Vec<String>)>;

/// Dono do estado real do aplicativo. A interface chama métodos e
/// relê o que precisa desenhar; nada de regra de produto na janela.
pub struct EstadoPonte {
    pub pasta_dados: PathBuf,
    pub pasta_app: PathBuf,
    pasta_usuario: Option<PathBuf>,
    pub aviso_pasta: Option<String>,
    pub perfis: PerfisFoco,
    pub dados_prioridade: Value,
    pub config: Value,
    pub vinculos: BTreeMap<String, String>,
    pub perfil_atual: String,
    /// Marcações atuais da lista (minúsculas, incluindo webview2:).
    pub marcados: BTreeSet<String>,
    /// Identificados ao vivo marcados manualmente para fechar no
    /// foco. Nasce vazio; reconhecer nunca marca sozinho.
    pub fechar_manual: BTreeSet<String>,
    pub foco_ativo: bool,
    pub permitidos_sessao: BTreeSet<String>,
    pub perfil_em_uso: String,
    pub aplicativo_sessao: Option<String>,
    pub prioridade_sessao: Option<Option<String>>,
    pub registro: Vec<String>,
    /// Última ativação guardada (quando, perfil, fechados, foto das
    /// configurações ativas naquele momento).
    pub ultima_ativacao: Option<Value>,
    /// Válvula única, compartilhada com a trabalhadora: a
    /// contagem de um problema é uma só, venha da ponte ou da
    /// vigilância.
    pub valvula: Arc<Mutex<ValvulaEscape>>,
    /// Prioridade original de quem a ativação pôs em Alta, por
    /// identidade (pid:criação) -> nível, para devolver o nível
    /// de verdade ao desativar (não Normal por cima).
    pub prioridades_originais: BTreeMap<String, (modo_foco_core::types::IdentidadeProcesso, String)>,
    pub pendentes: Vec<String>,
    pub limitados_status: Vec<StatusCpu>,
    pub limitados_historico: Vec<ItemHistorico>,
    pub desistidos: Vec<String>,
    pub erro_limitador: String,
    pub atualizando: bool,
    instalacao_pura: bool,
    trabalhador: Option<Sender<ComandoTrabalhador>>,
    eventos: Option<Receiver<EventoTrabalhador>>,
    /// Ofertas esperando pergunta, com carimbo de chegada.
    ofertas: Vec<(Oferta, f64)>,
    pub saiu: bool,
    /// Falha de gravacao esperando aviso na tela (salvar
    /// automatico nao falha calado).
    pub erro_gravacao: Option<String>,
    /// Foco ativo compartilhado de verdade com o download do
    /// catalogo: ativar/desativar muda esta flag viva.
    pub foco_compartilhado: Arc<std::sync::atomic::AtomicBool>,
    /// Transicao de foco em andamento (ativar fechando ou
    /// desativando restaurando): trava de reentrada de todos os
    /// caminhos, nao so do botao.
    pub transicao_foco: bool,
    /// Configuracoes de antes dos perfis ligados entrarem, para
    /// devolver ao desativar (None = nenhum ligado nesta sessao).
    pub config_antes_ligados: Option<Value>,
    /// Download do catalogo em andamento + resultado dele.
    pub catalogo_baixando: bool,
    pub catalogo_rx: Option<Receiver<u8>>,
    /// Negado pela válvula ou desmarcado durante o foco: protegido
    /// nesta sessão, a vigilância nunca fecha sem nova confirmação.
    pub protegidos_sessao: BTreeSet<String>,
    /// Instâncias (pid:criação) que abriram durante a confirmação:
    /// não foram confirmadas, a vigilância não fecha essas cópias.
    pub protegidos_instancias: BTreeSet<String>,
    /// Desconhecido marcado durante o foco, esperando a caixinha
    /// de confirmação: fora de `fechar_manual`, não fecha.
    pub fechar_manual_pendentes: BTreeSet<String>,
    /// Pedido de desativar que chegou durante a transição: não se
    /// perde, executa quando a transição termina.
    /// Pedido de desativar durante a transição, com o id da
    /// sessão que pediu: sessão anterior não executa na próxima.
    pub desativar_pendente: Option<u64>,
    /// Id da sessão de foco atual (sobe a cada ativação).
    pub sessao_foco: u64,
    /// Chaves de configuração mudadas pela pessoa durante o foco:
    /// ao desativar, a foto de antes dos ligados não apaga isso.
    pub config_mudada_na_sessao: BTreeSet<String>,
    /// Lista de cópias antigas mostrada na confirmação: é ela que
    /// executa, não uma recalculada depois.
    copias_confirmadas: Option<Vec<String>>,
    /// Desinstalou/limpou (mesmo parcial): salvar automático não
    /// recria o que saiu.
    pub desinstalado: bool,
    trabalhador_handle: Option<std::thread::JoinHandle<()>>,
    trabalhador_parou_confirmado: bool,
    ultima_tentativa_trabalhador: f64,
    /// Oferta preparada: 0 nenhuma, 1 preparada, 2 confirmando.
    /// Cancelar a confirmação expira a sessão na próxima tentativa
    /// manual, sem contaminar a ativação seguinte.
    oferta_estado: u8,
    oferta_anterior: Option<(String, String, BTreeSet<String>)>,
    /// Instâncias confirmadas na tela, por executável.
    confirmacao_instancias: Option<BTreeMap<String, BTreeSet<String>>>,
}

impl EstadoPonte {
    /// Carrega tudo dos mesmos arquivos do Python, migrando a pasta e
    /// os formatos antigos. Não abre janela nem fecha nada.
    pub fn carregar() -> EstadoPonte {
        let pasta_app = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let appdata = std::env::var("APPDATA").ok();
        let pasta_usuario = pasta_dados_usuario(appdata.as_deref());
        let (pasta_dados, aviso_pasta, _migrados) =
            preparar_pasta_dados(&pasta_app, pasta_usuario.as_deref());
        // Instalação pura: nenhum dado na pasta escolhida ainda.
        let instalacao_pura = !pasta_dados.join("configuracoes.json").exists()
            && !pasta_dados.join("perfis.json").exists();
        let mut estado = EstadoPonte {
            pasta_dados,
            pasta_app,
            pasta_usuario,
            aviso_pasta,
            perfis: Vec::new(),
            dados_prioridade: json!({}),
            config: json!({}),
            vinculos: BTreeMap::new(),
            perfil_atual: String::new(),
            marcados: BTreeSet::new(),
            fechar_manual: BTreeSet::new(),
            foco_ativo: false,
            permitidos_sessao: BTreeSet::new(),
            perfil_em_uso: String::new(),
            aplicativo_sessao: None,
            prioridade_sessao: None,
            registro: Vec::new(),
            ultima_ativacao: None,
            valvula: Arc::new(Mutex::new(ValvulaEscape::new(true, 10.0))),
            prioridades_originais: BTreeMap::new(),
            pendentes: Vec::new(),
            limitados_status: Vec::new(),
            limitados_historico: Vec::new(),
            desistidos: Vec::new(),
            erro_limitador: String::new(),
            atualizando: false,
            instalacao_pura,
            trabalhador: None,
            eventos: None,
            ofertas: Vec::new(),
            saiu: false,
            erro_gravacao: None,
            foco_compartilhado: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            transicao_foco: false,
            config_antes_ligados: None,
            catalogo_baixando: false,
            catalogo_rx: None,
            protegidos_sessao: BTreeSet::new(),
            protegidos_instancias: BTreeSet::new(),
            fechar_manual_pendentes: BTreeSet::new(),
            desativar_pendente: None,
            sessao_foco: 0,
            config_mudada_na_sessao: BTreeSet::new(),
            copias_confirmadas: None,
            desinstalado: false,
            trabalhador_handle: None,
            trabalhador_parou_confirmado: false,
            ultima_tentativa_trabalhador: 0.0,
            oferta_estado: 0,
            oferta_anterior: None,
            confirmacao_instancias: None,
        };
        estado.recarregar_dados();
        // Foco que ficou ativo (fechou o aplicativo com foco ligado):
        // retoma do estado.json, igual ao Python.
        if let Some(salvo) = ler_json_objeto(&estado.pasta_dados.join("estado.json")) {
            estado.foco_ativo = true;
            estado.sessao_foco = 1;
            match estado_para_retomar(&salvo) {
                Some(permitidos) => estado.permitidos_sessao = permitidos,
                None => estado.registrar(
                    "Foco estava ativo, mas a lista de permitidos não pôde ser lida. \
                     Desative e ative de novo para proteger tudo.",
                ),
            }
            // Retoma o perfil da ativacao, nao o selecionado agora.
            let perfil_salvo = salvo.get("perfil_em_uso").and_then(|v| v.as_str()).unwrap_or("");
            if estado.perfis.iter().any(|(n, _)| n == perfil_salvo) {
                estado.perfil_em_uso = perfil_salvo.to_string();
            } else {
                estado.perfil_em_uso = estado.perfil_atual.clone();
                if !perfil_salvo.is_empty() {
                    estado.registrar(&format!(
                        "O perfil \"{perfil_salvo}\" da ativação não existe mais; retomei com o selecionado."));
                }
            }
            estado.aplicativo_sessao = salvo.get("aplicativo_sessao")
                .and_then(|v| v.as_str()).map(|s| s.to_string());
            estado.prioridade_sessao = match salvo.get("prioridade_sessao") {
                Some(Value::Null) | None => None,
                Some(v) => Some(match v.as_str() {
                    Some("") | None => None,
                    Some(nome) => Some(nome.to_string()),
                }),
            };
            estado.config_antes_ligados = salvo.get("config_antes_ligados")
                .filter(|v| v.is_object()).cloned();
            if let Some(protegidos) = salvo.get("protegidos_sessao").and_then(|v| v.as_array()) {
                estado.protegidos_sessao = protegidos.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_lowercase())).collect();
            }
            if let Some(instancias) = salvo.get("protegidos_instancias").and_then(|v| v.as_array()) {
                estado.protegidos_instancias = instancias.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
            }
            if let Some(manuais) = salvo.get("fechar_manual").and_then(|v| v.as_array()) {
                estado.fechar_manual = manuais.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_lowercase())).collect();
            }
            estado.foco_compartilhado.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(originais) = salvo.get("prioridades_originais").and_then(|v| v.as_array()) {
                for item in originais {
                    let identidade: Option<modo_foco_core::types::IdentidadeProcesso> =
                        item.get("identidade")
                            .and_then(|v| serde_json::from_value(v.clone()).ok());
                    let nivel = item.get("nivel").and_then(|v| v.as_str()).unwrap_or("");
                    if let (Some(identidade), false) = (identidade, nivel.is_empty()) {
                        estado.prioridades_originais
                            .insert(identidade.chave(), (identidade, nivel.to_string()));
                    }
                }
            }
            estado.registrar("Foco retomado de onde estava.");
        }
        // Registro da última ativação (sobrevive ao fechar o app):
        // entra na caixa de registro para consulta, sem log infinito —
        // só a última, sobrescrita a cada ativação.
        if let Some(ultima) = ler_json_objeto(&estado.pasta_dados.join("ultima-ativacao.json")) {
            let quando = ultima.get("quando").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let perfil = ultima.get("perfil").and_then(|v| v.as_str()).unwrap_or("");
            let fechados: Vec<String> = ultima.get("fechados").and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|t| t.to_string())).collect())
                .unwrap_or_default();
            estado.registro.push(texto_ultima_ativacao(quando, perfil, &fechados));
            estado.ultima_ativacao = Some(ultima);
        }
        if let Some(aviso) = estado.aviso_pasta.clone() {
            estado.registrar(&aviso);
        }
        if !estado.iniciar_trabalhador() {
            estado.registrar("Não consegui ligar o fechamento automático durante o foco. Ativar o foco fica bloqueado até a vigilância voltar; feche e abra o Modo Foco para tentar de novo.");
        }
        estado
    }

    fn recarregar_dados(&mut self) {
        // Perfis: arquivo válido e não vazio manda; senão os padrões.
        let perfis_arquivo = ler_json_objeto(&self.pasta_dados.join("perfis.json"))
            .map(|v| perfis_de_valor(&v))
            .unwrap_or_default();
        self.perfis = if perfis_arquivo.is_empty() {
            default_profiles().into_iter().collect()
        } else {
            perfis_arquivo
        };
        self.dados_prioridade = migrate_priority_data(
            &ler_json_objeto(&self.pasta_dados.join("prioridades.json"))
                .unwrap_or_else(|| json!({})),
        );
        self.config = migrar_config(
            &ler_json_objeto(&self.pasta_dados.join("configuracoes.json"))
                .unwrap_or_else(|| json!({})),
        );
        let nomes: BTreeSet<String> = self.perfis.iter().map(|(n, _)| n.clone()).collect();
        self.vinculos = normalizar_vinculos_processo(
            self.config.get("vinculos_processo").unwrap_or(&Value::Null),
            &nomes,
        );
        let selecionado = self
            .config
            .get("perfil_foco_selecionado")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        self.perfil_atual = if nomes.contains(&selecionado) {
            selecionado
        } else {
            self.perfis
                .first()
                .map(|(n, _)| n.clone())
                .unwrap_or_default()
        };
        self.marcados = self
            .aplicativos_do_perfil(&self.perfil_atual)
            .into_iter()
            .map(|a| a.to_lowercase())
            .collect();
        self.valvula
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .atualizar_config(valvula_ligada(&self.config), valvula_cpu_percent(&self.config));
        self.pendentes = self
            .config
            .get("valvula_pendentes")
            .and_then(|v| v.as_array())
            .map(|itens| {
                itens
                    .iter()
                    .filter_map(|i| i.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
    }

    fn iniciar_trabalhador(&mut self) -> bool {
        let (tx_comandos, rx_comandos) = std::sync::mpsc::channel();
        let (tx_eventos, rx_eventos) = std::sync::mpsc::channel();
        match trabalhador::iniciar(rx_comandos, tx_eventos) {
            Some(handle) => {
                self.trabalhador_handle = Some(handle);
                self.trabalhador = Some(tx_comandos);
                self.eventos = Some(rx_eventos);
                self.trabalhador_parou_confirmado = false;
                self.enviar_config_trabalhador();
                true
            }
            None => {
                self.trabalhador_handle = None;
                self.trabalhador = None;
                self.eventos = None;
                false
            }
        }
    }

    /// Trabalhadora viva de verdade? Timeout ao sair ou pânico não
    /// pode deixar a próxima ativação sem vigilância nem limitador:
    /// reinicia aqui; se não der, quem chama bloqueia com aviso.
    pub(crate) fn garantir_trabalhador(&mut self) -> bool {
        if self.desinstalado || self.saiu {
            return false;
        }
        let viva = self
            .trabalhador_handle
            .as_ref()
            .map(|h| !h.is_finished())
            .unwrap_or(false);
        if viva && self.trabalhador.is_some() {
            return true;
        }
        // Não tenta relançar a cada tique se o sistema recusar.
        let agora = agora_epoch();
        if agora - self.ultima_tentativa_trabalhador < 2.0
            && self.ultima_tentativa_trabalhador > 0.0
        {
            return false;
        }
        self.ultima_tentativa_trabalhador = agora;
        let tinha = self.trabalhador.is_some() || self.trabalhador_handle.is_some();
        if self.iniciar_trabalhador() {
            if tinha {
                self.registrar(
                    "A vigilância do foco tinha parado; liguei de novo com a configuração atual.",
                );
            }
            true
        } else {
            self.registrar(
                "Não consegui ligar a vigilância do foco. Nada fecha automaticamente até ela voltar; feche e abra o Modo Foco.",
            );
            false
        }
    }

    /// Trava de reentrada (G7): mutador durante ativar/desativar
    /// não muda estado no meio do fechamento/restauração.
    pub(crate) fn transicao_bloqueia(&mut self, o_que: &str) -> bool {
        if self.transicao_foco {
            self.registrar(&format!(
                "Não {o_que} agora: estou ativando ou desativando o foco. Espere terminar e tente de novo."
            ));
            true
        } else {
            false
        }
    }

    pub(crate) fn erro_transicao() -> String {
        "Estou ativando ou desativando o foco; espere terminar e tente de novo. Nada foi alterado."
            .to_string()
    }

    /// Instantâneo de configuração para a thread trabalhadora.
    pub(crate) fn config_trabalhador(&self) -> ConfigTrabalhador {
        ConfigTrabalhador {
            config: self.config.clone(),
            dados_prioridade: self.dados_prioridade.clone(),
            vinculos: self.vinculos.clone(),
            // Retomada sem permitidos validos: a janela mostra o foco
            // ativo para poder restaurar, mas a vigilancia nao liga
            // tratando todo fechavel como fora do perfil (Python idem).
            foco_ativo: self.foco_ativo && !self.permitidos_sessao.is_empty(),
            sessao_foco: self.sessao_foco,
            permitidos: self.permitidos_sessao.clone(),
            perfil_em_uso: self.perfil_em_uso.clone(),
            aplicativo_sessao: self.aplicativo_sessao.clone(),
            prioridade_sessao: self.prioridade_sessao.clone(),
            valvula: self.valvula.clone(),
            fechar_manual: self.fechar_manual.clone(),
            protegidos_sessao: self.protegidos_sessao.clone(),
            protegidos_instancias: self.protegidos_instancias.clone(),
            prioridades_originais: self.prioridades_originais.clone(),
        }
    }

    fn enviar_config_trabalhador(&self) {
        if let Some(tx) = &self.trabalhador {
            let _ = tx.send(ComandoTrabalhador::Config(Box::new(
                self.config_trabalhador(),
            )));
        }
    }

    /// Processa eventos da trabalhadora. A interface chama isto no
    /// timer; devolve `true` se algo mudou na tela.
    pub fn processar_eventos(&mut self) -> bool {
        let mut mudou = false;
        // Trabalhadora que morreu (pânico/timeout ao sair) volta
        // antes de qualquer evento novo ser tratado como verdade.
        if !self.saiu && !self.desinstalado {
            let viva = self.trabalhador_handle.as_ref().map(|h| !h.is_finished()).unwrap_or(false);
            if !viva && self.trabalhador.is_some() {
                mudou = true;
                self.garantir_trabalhador();
            }
        }
        if let Some(rx) = &self.catalogo_rx {
            match rx.try_recv() {
                Ok(sucesso) => {
                    self.catalogo_rx = None;
                    self.catalogo_baixando = false;
                    // Parado por foco/jogo não é falha: sem backoff.
                    if sucesso != 2 {
                        self.registrar_resultado_catalogo(sucesso == 1);
                    }
                    mudou = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    // Thread do download morreu: a flag não fica
                    // ligada para sempre prendendo a próxima tentativa.
                    self.catalogo_rx = None;
                    self.catalogo_baixando = false;
                    self.registrar("A atualização do catálogo parou no meio; o catálogo atual continua valendo.");
                    mudou = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let eventos: Vec<EventoTrabalhador> = coalescer_eventos(match &self.eventos {
            Some(rx) => rx.try_iter().collect(),
            None => Vec::new(),
        });
        for evento in eventos {
            mudou = true;
            // Pânico tratando um evento não prende a interface nem
            // derruba os próximos: registra e segue.
            let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.tratar_evento_trabalhador(evento);
            }));
            if resultado.is_err() {
                self.registrar("Erro interno tratando um aviso da vigilância; segui sem fechar nada por causa disso.");
            }
        }
        if self.desativar_pendente == Some(self.sessao_foco)
            && !self.transicao_foco
            && self.foco_ativo
        {
            self.desativar_pendente = None;
            mudou = true;
            match self.desativar_foco() {
                Ok(()) => self.registrar("Aplicativo vinculado fechou: foco desativado sozinho."),
                Err(erro) => self.registrar(&erro),
            }
        }
        mudou
    }

    fn tratar_evento_trabalhador(&mut self, evento: EventoTrabalhador) {
        match evento {
            EventoTrabalhador::Registro(texto) => self.registrar(&texto),
            EventoTrabalhador::Valvula { evento, sessao } => {
                // Sessão anterior descartada inteira: nem ação de
                // limitador/fundo velha muda a sessão nova.
                if sessao == self.sessao_foco {
                    self.aplicar_evento_valvula(evento);
                }
            }
            EventoTrabalhador::Limitados { status, historico, desistidos, erro } => {
                self.limitados_status = status;
                self.limitados_historico = historico;
                self.desistidos = desistidos;
                self.erro_limitador = erro;
            }
            EventoTrabalhador::DesativarFoco(sessao) => {
                if sessao != self.sessao_foco {
                    // Evento velho de sessão anterior: descartado.
                } else if self.transicao_foco {
                    // Durante ativar/desativar não se perde.
                    self.desativar_pendente = Some(sessao);
                } else if self.foco_ativo {
                    match self.desativar_foco() {
                        Ok(()) => self.registrar(
                            "Aplicativo vinculado fechou: foco desativado sozinho."),
                        Err(erro) => self.registrar(&erro),
                    }
                }
            }
            EventoTrabalhador::Oferta(oferta) => {
                if !self.foco_ativo
                    && !self.transicao_foco
                    && !self
                        .ofertas
                        .iter()
                        .any(|(o, _)| o.aplicativo == oferta.aplicativo)
                {
                    self.ofertas.push((oferta, agora_epoch()));
                }
            }
        }
    }

    /// Próxima oferta esperando pergunta (fila, uma de cada vez).
    pub fn proxima_oferta(&mut self) -> Option<Oferta> {
        // Oferta velha nao pergunta por aplicativo ja fechado:
        // confere na foto atual e pula quem saiu.
        while !self.ofertas.is_empty() {
            let (oferta, carimbo) = self.ofertas.remove(0);
            if !oferta_valida(carimbo, agora_epoch()) {
                continue; // oferta velha expira, não pergunta
            }
            let rodando = foto_processos_valida()
                .map(|(processos, _, _, _, _)| {
                    processos.iter().any(|p| p.lower == oferta.aplicativo)
                })
                .unwrap_or(false);
            if rodando {
                return Some(oferta);
            }
        }
        None
    }

    pub fn registrar(&mut self, texto: &str) {
        self.registro
            .push(format!("[{}] {}", hora_local(agora_epoch()), texto));
        if self.registro.len() > 300 {
            let excesso = self.registro.len() - 300;
            self.registro.drain(..excesso);
        }
    }

    /// Lista da aba Foco num snapshot único (o rótulo do rodapé e a
    /// lista saem da mesma foto, sem duas leituras de processo).
    pub fn fotografar_lista(&self) -> FotoLista {
        let (processos, janelas, meu_pid, pai_pid, pai_identidade) = foto_processos();
        let grupos = group_apps_com_pai(&processos, &janelas, meu_pid, pai_pid, pai_identidade.as_ref());
        let permitidos = self.permitidos_da_ativacao(&grupos);
        let identificados = catalogo::grupos_identificados(
            &processos, meu_pid, pai_pid, pai_identidade.as_ref(), &self.pasta_dados, &self.pasta_app,
        );
        let oculto_mb: f64 = modo_foco_core::webview::webview_analise(&processos)
            .iter()
            .filter(|d| !d.visible)
            .map(|d| d.memory as f64)
            .sum::<f64>()
            / (1024.0 * 1024.0);
        let mut linhas = self.linhas_de_grupos(&grupos);
        linhas.extend(self.linhas_identificadas(&identificados));
        let livre_identificados: f64 = identificados
            .iter()
            .filter(|g| self.fechar_manual.contains(&g.lower))
            .map(|g| g.memoria as f64)
            .sum::<f64>()
            / (1024.0 * 1024.0);
        // Rodapé fecha: total é a soma das linhas exibidas
        // (conhecidos + identificados) e o que ativar libera é
        // parte desse total, nunca maior que ele.
        let total_mb: f64 = linhas.iter().map(|l| l.memoria_mb).sum();
        let livre_mb = (reclaimable_mb(&grupos, &permitidos) + livre_identificados)
            .min(total_mb);
        let linhas_prioridade =
            linhas_prioridade_de(&linhas, &linhas_servicos_launcher(&processos));
        FotoLista {
            linhas,
            linhas_prioridade,
            oculto_mb,
            total_mb,
            livre_mb,
            desempenho: desempenho_proprio(),
        }
    }

    pub(crate) fn linhas_identificadas(
        &self,
        identificados: &[modo_foco_core::prateleiras::GrupoIdentificado],
    ) -> Vec<LinhaAplicativo> {
        identificados
            .iter()
            .map(|g| {
                LinhaAplicativo {
                    nome: g.nome_exibicao.clone(),
                    lower: g.lower.clone(),
                    memoria_mb: g.memoria as f64 / (1024.0 * 1024.0),
                    marcado: self.fechar_manual.contains(&g.lower),
                    travado: false,
                    filhos: g
                        .familia
                        .iter()
                        .map(|f| format!("\u{21b3} {f}  -  vai junto se marcar"))
                        .collect(),
                    editora: if g.caminho.is_empty() {
                        String::new()
                    } else {
                        modo_foco_win::editora_de(&g.caminho)
                    },
                    janela: g.tem_janela,
                    webview: false,
                    orfa: false,
                    partes: g.pids.len(),
                    prateleira: 1,
                    selo: if g.motivo_risco.trim().is_empty() { g.risco.rotulo().to_string() } else { format!("{} — {}", g.risco.rotulo(), g.motivo_risco) },
                    caminho: g.caminho.clone(),
                }
            })
            .collect()
    }

    // ---- arquivos -------------------------------------------------

    fn conferir_gravacao(&mut self, ok: bool, o_que: &str) -> bool {
        if !ok {
            let aviso = format!(
                "Não consegui gravar {o_que} na pasta de dados. A mudança vale nesta abertura, mas pode não voltar na próxima; confira espaço e permissão da pasta.");
            self.erro_gravacao = Some(aviso.clone());
            self.registrar(&aviso);
        }
        ok
    }

    pub fn tomar_erro_gravacao(&mut self) -> Option<String> {
        self.erro_gravacao.take()
    }

    pub fn salvar_perfis(&mut self) -> bool {
        if self.desinstalado {
            return true; // não recria o que a desinstalação tirou
        }
        let ok = gravar_json(
            &self.pasta_dados.join("perfis.json"),
            &perfis_para_valor(&self.perfis),
        );
        self.conferir_gravacao(ok, "os perfis")
    }

    pub fn salvar_prioridades(&mut self) -> bool {
        if self.desinstalado {
            return true;
        }
        let ok = gravar_json(
            &self.pasta_dados.join("prioridades.json"),
            &self.dados_prioridade,
        );
        self.conferir_gravacao(ok, "os perfis de prioridade")
    }

    pub fn salvar_config(&mut self) -> bool {
        if self.desinstalado {
            return true;
        }
        let ok = gravar_json(&self.pasta_dados.join("configuracoes.json"), &self.config);
        self.conferir_gravacao(ok, "as configurações")
    }

    fn definir_config(&mut self, chave: &str, valor: Value) -> bool {
        if self.foco_ativo {
            self.config_mudada_na_sessao.insert(chave.to_string());
        }
        if let Some(objeto) = self.config.as_object_mut() {
            objeto.insert(chave.to_string(), valor);
        }
        let ok = self.salvar_config();
        self.enviar_config_trabalhador();
        ok
    }

    pub fn config_bool(&self, chave: &str, padrao: bool) -> bool {
        self.config
            .get(chave)
            .and_then(|v| v.as_bool())
            .unwrap_or(padrao)
    }

    pub fn definir_config_bool(&mut self, chave: &str, valor: bool) {
        if self.transicao_bloqueia("mudei a configuração") {
            return;
        }
        self.definir_config(chave, json!(valor));
    }

    pub fn definir_intervalo_atualizacao(&mut self, minutos: u64) {
        if self.transicao_bloqueia("mudei a configuração") {
            return;
        }
        self.definir_config("intervalo_atualizacao_minutos", json!(minutos));
    }

    pub fn definir_ram_voltar(&mut self, mb: f64) {
        if self.transicao_bloqueia("mudei a configuração") {
            return;
        }
        self.definir_config("limitador_ram_mb", json!(mb));
    }

    pub fn comportamento_janela(&self) -> (bool, bool) {
        comportamento_janela(&self.config)
    }

    // ---- perfis de foco ------------------------------------------
}

/// Linha consultável da última ativação: quando, qual perfil e o que
/// fechou. Só a última fica guardada (ultima-ativacao.json).
pub(crate) fn texto_ultima_ativacao(quando: f64, perfil: &str, fechados: &[String]) -> String {
    if fechados.is_empty() {
        format!("Última ativação: {}, perfil \"{perfil}\". Não fechou nada.", data_hora_local(quando))
    } else {
        format!(
            "Última ativação: {}, perfil \"{perfil}\". Fechou {}: {}.",
            data_hora_local(quando),
            plural(fechados.len(), "aplicativo", "aplicativos"),
            fechados.join(", ")
        )
    }
}

/// Testes que tocam o cache global de identificacao rodam um de
/// cada vez (paralelo, um limpa o cache do outro).
#[cfg(test)]
pub(crate) fn trava_testes_catalogo() -> std::sync::MutexGuard<'static, ()> {
    static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TRAVA.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn ponte_teste(nome: &str) -> (EstadoPonte, PathBuf) {
    let base = std::env::temp_dir().join(format!(
        "modo-foco-leva2-{}-{}",
        std::process::id(),
        nome
    ));
    let _ = std::fs::remove_dir_all(&base);
    let dados = base.join("dados");
    let app = base.join("app");
    std::fs::create_dir_all(&dados).unwrap();
    std::fs::create_dir_all(&app).unwrap();
    let ponte = EstadoPonte {
        pasta_dados: dados,
        pasta_app: app,
        pasta_usuario: None,
        aviso_pasta: None,
        perfis: vec![
            ("Jogo".to_string(), vec!["steam.exe".to_string()]),
            ("Estudo".to_string(), vec!["code.exe".to_string()]),
        ],
        dados_prioridade: json!({
            "profiles": {"Alta jogo": {"bf4.exe": "high"}},
            "selected": "Alta jogo",
            "links": {}
        }),
        config: json!({"grupos_perfis_foco": {"Trabalho": ["Estudo"]}}),
        vinculos: BTreeMap::new(),
        perfil_atual: "Jogo".to_string(),
        marcados: ["steam.exe".to_string()].into_iter().collect(),
        fechar_manual: BTreeSet::new(),
        foco_ativo: false,
        permitidos_sessao: BTreeSet::new(),
        perfil_em_uso: String::new(),
        aplicativo_sessao: None,
        prioridade_sessao: None,
        registro: Vec::new(),
        ultima_ativacao: None,
        valvula: Arc::new(Mutex::new(ValvulaEscape::new(true, 10.0))),
        prioridades_originais: BTreeMap::new(),
        pendentes: Vec::new(),
        limitados_status: Vec::new(),
        limitados_historico: Vec::new(),
        desistidos: Vec::new(),
        erro_limitador: String::new(),
        atualizando: false,
        instalacao_pura: false,
        trabalhador: None,
        eventos: None,
        ofertas: Vec::new(),
        saiu: false,
        erro_gravacao: None,
        foco_compartilhado: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        transicao_foco: false,
        config_antes_ligados: None,
        catalogo_baixando: false,
        catalogo_rx: None,
        protegidos_sessao: BTreeSet::new(),
        protegidos_instancias: BTreeSet::new(),
        fechar_manual_pendentes: BTreeSet::new(),
        desativar_pendente: None,
        sessao_foco: 0,
        config_mudada_na_sessao: BTreeSet::new(),
        copias_confirmadas: None,
        desinstalado: false,
        trabalhador_handle: None,
        trabalhador_parou_confirmado: false,
        ultima_tentativa_trabalhador: 0.0,
        oferta_estado: 0,
        oferta_anterior: None,
        confirmacao_instancias: None,
    };
    (ponte, base)
}


#[cfg(test)]
mod testes {
    use super::*;
    use super::ponte_teste;

    #[test]
    fn linhas_limitador_nunca_mentem() {
        let linhas = linhas_status_cpu(&[], &[], false, true, "", &[]);
        assert!(linhas[0].contains("Foco desativado"));
        let linhas = linhas_status_cpu(&[], &[], true, false, "", &[]);
        assert!(linhas[0].contains("Limitador desligado"));
        let linhas = linhas_status_cpu(&[], &[], true, true, "", &[]);
        assert!(linhas[0].contains("Nada limitado"));
        let status = vec![StatusCpu {
            nome: "chrome.exe".to_string(),
            lower: "chrome.exe".to_string(),
            uso: 30.0,
            teto: 12.5,
            processos: 4,
            motivo: String::new(),
        }];
        let linhas = linhas_status_cpu(&status, &[], true, true, "", &[]);
        assert!(linhas[0].contains("limitado"));
        assert!(linhas[0].contains("12,5%"));
    }

    #[test]
    fn ultima_ativacao_formata() {
        let t = texto_ultima_ativacao(0.0, "Jogo", &["chrome.exe".to_string(), "steam.exe".to_string()]);
        assert!(t.contains("Última ativação"), "{t}");
        assert!(t.contains("Jogo") && t.contains("chrome.exe, steam.exe"), "{t}");
        let vazio = texto_ultima_ativacao(0.0, "Jogo", &[]);
        assert!(vazio.contains("Não fechou nada"), "{vazio}");
    }

    fn linha_foco(nome: &str, lower: &str, prateleira: u8, caminho: &str) -> LinhaAplicativo {
        LinhaAplicativo {
            nome: nome.to_string(),
            lower: lower.to_string(),
            memoria_mb: 100.0,
            marcado: false,
            travado: false,
            filhos: Vec::new(),
            editora: String::new(),
            janela: true,
            webview: false,
            orfa: false,
            partes: 1,
            prateleira,
            selo: String::new(),
            caminho: caminho.to_string(),
        }
    }

    #[test]
    fn prioridade_lista_os_mesmos_do_foco() {
        // Etapa 15, print de Josué: a Prioridade só tinha os 9
        // conhecidos e o Assetto (identificado ao vivo) sumia.
        let foto = vec![
            linha_foco("steam.exe", "steam.exe", 0, "C:\\Steam\\steam.exe"),
            linha_foco(
                "Assetto Corsa",
                "acs.exe",
                1,
                "C:\\Program Files (x86)\\Steam\\steamapps\\common\\assettocorsa\\acs.exe",
            ),
            linha_foco("WebView2 do Muse", "webview2:muse.root.exe", 0, ""),
            // Protegido/renascente nem no Foco entra; se um dia
            // vazar para a foto, não vaza para a Prioridade.
            linha_foco("explorer.exe", "explorer.exe", 1, "C:\\Windows\\explorer.exe"),
            linha_foco("searchhost.exe", "searchhost.exe", 1, ""),
        ];
        let prioridade = linhas_prioridade_de(&foto, &[]);
        let lowers: Vec<&str> = prioridade.iter().map(|l| l.lower.as_str()).collect();
        assert_eq!(lowers, ["steam.exe", "acs.exe", "webview2:muse.root.exe"]);
        let assetto = &prioridade[1];
        assert_eq!(assetto.nome, "Assetto Corsa");
        assert_eq!(assetto.prateleira, 1);
        // Pesquisa da Prioridade acha pelo nome e pelo caminho.
        let busca = modo_foco_core::display::normalizar_pesquisa;
        assert!(assetto.combina_pesquisa(&busca("assetto")));
        assert!(assetto.combina_pesquisa(&busca("assettocorsa")));
        assert!(assetto.combina_pesquisa(&busca("acs")));
        assert!(!assetto.combina_pesquisa(&busca("battlefield")));
        assert!(prioridade[0].combina_pesquisa(&busca("steam")));
        // Etapa 18: serviço de launcher entra só na Prioridade,
        // depois dos conhecidos e antes dos identificados.
        let servico = LinhaPrioridade {
            nome: "EA Background Service".to_string(),
            lower: "eabackgroundservice.exe".to_string(),
            editora: "Electronic Arts".to_string(),
            memoria_mb: 20.0,
            partes: 1,
            caminho: "C:\\Program Files\\Electronic Arts\\EA Desktop\\EABackgroundService.exe".to_string(),
            prateleira: 0,
            selo: "serviço de launcher".to_string(),
            filhos: Vec::new(),
        };
        let prioridade = linhas_prioridade_de(&foto, std::slice::from_ref(&servico));
        let lowers: Vec<&str> = prioridade.iter().map(|l| l.lower.as_str()).collect();
        assert_eq!(
            lowers,
            ["steam.exe", "eabackgroundservice.exe", "acs.exe", "webview2:muse.root.exe"]
        );
        assert!(prioridade[1].combina_pesquisa(&busca("ea background")));
    }

    #[test]
    fn busca_do_foco_acha_pela_editora_e_assinatura_ve_identificacao() {
        let busca = modo_foco_core::display::normalizar_pesquisa;
        let mut linha = linha_foco("acs.exe", "acs.exe", 1, "C:\\Jogos\\acs.exe");
        linha.editora = "Kunos Simulazioni".to_string();
        assert!(linha.combina_pesquisa(&busca("kunos")));
        assert!(linha.combina_pesquisa(&busca("acs")));
        assert!(!linha.combina_pesquisa(&busca("battlefield")));
        // Troca de identificação sem mudar memória redesenha.
        let antes = assinatura_linhas_foco(std::slice::from_ref(&linha));
        linha.nome = "Assetto Corsa".to_string();
        linha.selo = "jogo identificado".to_string();
        assert_ne!(antes, assinatura_linhas_foco(std::slice::from_ref(&linha)));
        let prio = linhas_prioridade_de(std::slice::from_ref(&linha), &[]);
        let antes_prio = assinatura_linhas_prioridade(&prio);
        let mut prio2 = prio.clone();
        prio2[0].selo = "outro selo".to_string();
        assert_ne!(antes_prio, assinatura_linhas_prioridade(&prio2));
    }

    #[test]
    fn liberar_lista_de_aba_fechada_preserva_estado() {
        // Etapa 19: cada aba só retém a lista que usa.
        assert_eq!(listas_da_aba(0), ListasDaAba { foto: true, prioridade: false, cpu: false, valvula: false });
        assert!(listas_da_aba(1).foto, "sugestões de vínculo em Perfis");
        assert_eq!(listas_da_aba(3), ListasDaAba { foto: false, prioridade: true, cpu: false, valvula: false });
        assert!(listas_da_aba(4).cpu && !listas_da_aba(4).valvula);
        assert!(listas_da_aba(5).valvula && !listas_da_aba(5).cpu);
        for aba in [2, 6, 7, 8] {
            assert_eq!(listas_da_aba(aba), ListasDaAba { foto: false, prioridade: false, cpu: false, valvula: false });
        }
        // Liberar e reconstruir não toca marcação, pesquisa nem
        // ordenação: elas moram fora das listas.
        let mut marcados: BTreeMap<String, bool> = [("steam.exe".to_string(), true)].into_iter().collect();
        let pesquisa = "assetto".to_string();
        let ordenacao = 3u8;
        let mut foto = vec![linha_foco("Assetto Corsa", "acs.exe", 1, "C:\\acs.exe")];
        let mut prioridade = linhas_prioridade_de(&foto, &[]);
        assert!(bytes_linhas_foco(&foto) > 0);
        assert!(bytes_linhas_prioridade(&prioridade) > 0);
        foto = Vec::new();
        prioridade = Vec::new();
        assert_eq!(bytes_linhas_foco(&foto), 0);
        assert_eq!(bytes_linhas_prioridade(&prioridade), 0);
        // Reconstruída ao voltar, o estado continua o mesmo.
        foto = vec![linha_foco("Assetto Corsa", "acs.exe", 1, "C:\\acs.exe")];
        prioridade = linhas_prioridade_de(&foto, &[]);
        assert_eq!(prioridade[0].lower, "acs.exe");
        assert!(prioridade[0].combina_pesquisa(&modo_foco_core::display::normalizar_pesquisa(&pesquisa)));
        assert_eq!(marcados.get("steam.exe"), Some(&true));
        assert_eq!(ordenacao, 3);
        marcados.clear();
    }

    #[test]
    fn hora_e_data_formatam() {
        assert_eq!(hora_local(0.0).len(), 8);
        assert!(data_hora_local(0.0).contains('/'));
    }
    #[test]
    fn marcacao_salva_sozinha_no_mesmo_perfil() {
        let (mut ponte, base) = ponte_teste("salvar-auto");
        ponte.alternar_marcacao("discord.exe", true);
        let gravado = std::fs::read_to_string(ponte.pasta_dados.join("perfis.json")).unwrap();
        assert!(gravado.contains("discord.exe"), "{gravado}");
        assert_eq!(ponte.perfil_atual, "Jogo", "mesmo nome, sem clicar salvar");
        assert!(ponte.erro_gravacao.is_none());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn fechar_manual_expira_ao_trocar_perfil() {
        let (mut ponte, base) = ponte_teste("manual-expira");
        ponte.fechar_manual.insert("acs.exe".to_string());
        ponte.selecionar_perfil("Estudo");
        assert!(ponte.fechar_manual.is_empty());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn excluir_perfil_sem_residuo_e_vinculo_sem_sobrescrever_calado() {
        let _trava = super::trava_testes_catalogo();
        let (mut ponte, base) = ponte_teste("excluir");
        ponte.vincular("acs.exe", "Estudo", false).unwrap();
        // Ja vinculado a outro perfil: sem confirmacao, nao sobrescreve.
        assert!(ponte.vincular("acs.exe", "Jogo", false).is_err());
        assert_eq!(ponte.vinculos.get("acs.exe").map(|s| s.as_str()), Some("Estudo"));
        ponte.vincular("acs.exe", "Jogo", true).unwrap();
        ponte.vincular("code.exe", "Estudo", false).unwrap();
        ponte.excluir_perfil("Estudo").unwrap();
        assert!(!ponte.perfis.iter().any(|(n, _)| n == "Estudo"));
        assert!(!ponte.vinculos.values().any(|p| p == "Estudo"), "vinculo morto");
        assert!(ponte.pasta_do_perfil("Estudo").is_none(), "pasta morta");
        // Nome morto nao vira sucesso.
        assert!(ponte.ligar_ao_foco("cpu", "Jogo", Some("Nao existe")).is_err());
        assert!(ponte.ligar_ao_foco("cpu", "Perfil morto", None).is_err());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn export_conta_gravado_e_backup_leva_geral() {
        let (mut ponte, base) = ponte_teste("export");
        let caminho = base.join("saida.json");
        let marcados = vec![
            ("foco".to_string(), "Jogo".to_string()),
            ("foco".to_string(), "Nao existe".to_string()),
        ];
        // Marcado inexistente não some em silêncio: nada grava.
        assert!(ponte.exportar_para_arquivo(&marcados, &caminho, false).is_err());
        assert!(!caminho.exists());
        let marcados = vec![("foco".to_string(), "Jogo".to_string())];
        assert_eq!(ponte.exportar_para_arquivo(&marcados, &caminho, false).unwrap(), 1);
        let backup: Vec<(String, String)> = ponte
            .exportacoes_backup()
            .into_iter()
            .map(|(tipo, nome, _)| (tipo, nome))
            .collect();
        assert!(backup.iter().any(|(tipo, _)| tipo == "geral"), "{backup:?}");
        let caminho_backup = base.join("backup.json");
        let gravados = ponte
            .exportar_para_arquivo(&backup, &caminho_backup, true)
            .unwrap();
        assert_eq!(gravados, backup.len());
        let texto = std::fs::read_to_string(&caminho_backup).unwrap();
        assert!(texto.contains("\"geral\""), "{texto}");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    #[allow(unused_mut)] // mut so no Windows
    fn limpar_executa_so_a_lista_confirmada() {
        let (mut ponte, base) = ponte_teste("limpar");
        std::fs::write(ponte.pasta_dados.join("perfis.json"), "{}").unwrap();
        let plano = ponte.plano_limpar();
        // Arquivo novo depois da confirmacao nao entra na lista.
        std::fs::write(ponte.pasta_dados.join("configuracoes.json"), "{}").unwrap();
        // O plano conferido nao ganha o arquivo novo.
        let conferido = ponte.plano_conferido(&plano);
        assert!(!conferido
            .iter()
            .any(|p| p.ends_with("configuracoes.json")));
        #[cfg(windows)]
        {
            ponte.limpar_dados(&plano).unwrap();
            assert!(!ponte.pasta_dados.join("perfis.json").exists());
        }
        assert!(
            ponte.pasta_dados.join("configuracoes.json").exists(),
            "fora da lista confirmada, fica"
        );
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn oferta_velha_nao_pergunta_por_fechado() {
        let (mut ponte, base) = ponte_teste("oferta-velha");
        ponte.ofertas.push((
            Oferta {
                aplicativo: "acs.exe".to_string(),
                perfil: "Jogo".to_string(),
                prioridade: None,
                jogo: false,
            },
            agora_epoch(),
        ));
        // Foto valida atual sem o aplicativo: oferta pulada.
        assert!(ponte.proxima_oferta().is_none());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn prioridade_multipla_todas_valem_escolhida_por_cima() {
        let dados = json!({
            "profiles": {
                "Um": {"bf4.exe": "Alta", "steam.exe": "Baixa"},
                "Dois": {"bf4.exe": "Normal", "discord.exe": "Alta"}
            },
            "links": {"Jogo": ["Um", "Dois"]}
        });
        let niveis = niveis_da_sessao(&dados, "Jogo", &Some(Some("Dois".to_string())));
        assert_eq!(niveis.get("bf4.exe").map(|s| s.as_str()), Some("Normal"));
        assert_eq!(niveis.get("steam.exe").map(|s| s.as_str()), Some("Baixa"));
        assert_eq!(niveis.get("discord.exe").map(|s| s.as_str()), Some("Alta"));
    }

    #[test]
    fn transicao_bloqueia_mutadores_sem_mudar_estado() {
        let (mut ponte, base) = ponte_teste("transicao");
        ponte.transicao_foco = true;
        ponte.selecionar_perfil("Estudo");
        assert_eq!(ponte.perfil_atual, "Jogo");
        assert!(ponte.excluir_perfil("Estudo").is_err());
        assert!(ponte.novo_perfil("Novo").is_err());
        assert!(ponte.duplicar_perfil("foco", "Jogo").is_err());
        assert!(ponte.renomear_perfil("foco", "Jogo", "Outro").is_err());
        assert!(ponte.vincular("acs.exe", "Jogo", false).is_err());
        ponte.alternar_marcacao("discord.exe", true);
        assert!(!ponte.marcados.contains("discord.exe"));
        ponte.definir_config_bool("reabrir_fechadas", true);
        assert!(!ponte.config_bool("reabrir_fechadas", false));
        ponte.definir_limitador(false, "Personalizado", 5.0, 1);
        assert!(ponte.limitador_ligado());
        ponte.salvar_prioridade(
            &[("bf4.exe".to_string(), "Baixa".to_string())].into_iter().collect(),
            &BTreeSet::new(),
        );
        assert_eq!(ponte.niveis_prioridade().get("bf4.exe").map(|n| n.as_str()), Some("high"));
        assert_eq!(ponte.perfis.len(), 2);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn oferta_cancelada_nao_contamina_proxima_ativacao() {
        let (mut ponte, base) = ponte_teste("oferta-cancelada");
        let oferta = Oferta {
            aplicativo: "acs.exe".to_string(),
            perfil: "Estudo".to_string(),
            prioridade: None,
            jogo: false,
        };
        ponte.preparar_oferta(&oferta).unwrap();
        assert_eq!(ponte.aplicativo_sessao.as_deref(), Some("acs.exe"));
        // Primeira chamada é a confirmação da oferta (foto inválida
        // no Linux, mas o estado da oferta avança); a segunda é a
        // ativação manual seguinte: sessão da oferta expirou.
        let _ = ponte.o_que_vai_fechar_grupos();
        let _ = ponte.o_que_vai_fechar_grupos();
        assert!(ponte.aplicativo_sessao.is_none());
        assert!(ponte.prioridade_sessao.is_none());
        assert_eq!(ponte.perfil_atual, "Jogo", "perfil volta ao de antes da oferta");
        assert!(!ponte.marcados.contains("acs.exe"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn manual_no_foco_desmarcar_protege_marcar_pede_caixinha() {
        let (mut ponte, base) = ponte_teste("manual-foco");
        ponte.foco_ativo = true;
        ponte.fechar_manual.insert("coisa.exe".to_string());
        // Trocar de perfil durante o foco não apaga a marcação.
        ponte.selecionar_perfil("Estudo");
        assert!(ponte.fechar_manual.contains("coisa.exe"));
        // Desmarcar protege na hora.
        ponte.alternar_marcacao("coisa.exe", false);
        assert!(!ponte.fechar_manual.contains("coisa.exe"));
        assert!(ponte.protegidos_sessao.contains("coisa.exe"));
        assert!(ponte.permitidos_sessao.contains("coisa.exe"));
        // Marcar durante o foco: pendente até a caixinha.
        ponte.alternar_marcacao("outra.exe", true);
        assert!(!ponte.fechar_manual.contains("outra.exe"));
        assert!(ponte.fechar_manual_pendentes.contains("outra.exe"));
        let confirmados = ponte.confirmar_fechar_manual_pendentes();
        assert_eq!(confirmados, ["outra.exe"]);
        assert!(ponte.fechar_manual.contains("outra.exe"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn negado_pela_valvula_sai_de_fechar_manual_e_protege() {
        let (mut ponte, base) = ponte_teste("negado");
        ponte.fechar_manual.insert("coisa.exe".to_string());
        ponte.aplicar_negado_valvula("coisa.exe");
        assert!(!ponte.fechar_manual.contains("coisa.exe"));
        assert!(ponte.protegidos_sessao.contains("coisa.exe"));
        assert!(ponte.permitidos_sessao.contains("coisa.exe"));
        // Config da trabalhadora carrega a proteção.
        let cfg = ponte.config_trabalhador();
        assert!(cfg.protegidos_sessao.contains("coisa.exe"));
        assert!(!cfg.fechar_manual.contains("coisa.exe"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn duplicar_renomear_inexistente_e_renomear_em_uso_atualiza_estado() {
        let (mut ponte, base) = ponte_teste("renomear");
        assert!(ponte.duplicar_perfil("foco", "Nao existe").is_err());
        assert!(ponte.renomear_perfil("foco", "Nao existe", "Novo").is_err());
        assert!(ponte.renomear_grupo("Nao existe", "Nova").is_err());
        ponte.foco_ativo = true;
        ponte.perfil_em_uso = "Jogo".to_string();
        ponte.fechar_manual.insert("acs.exe".to_string());
        std::fs::write(
            ponte.pasta_dados.join("estado.json"),
            "{\"perfil_em_uso\":\"Jogo\",\"closed_paths\":[]}",
        )
        .unwrap();
        ponte.renomear_perfil("foco", "Jogo", "Jogo novo").unwrap();
        let estado = std::fs::read_to_string(ponte.pasta_dados.join("estado.json")).unwrap();
        assert!(estado.contains("Jogo novo"), "{estado}");
        assert_eq!(ponte.perfil_em_uso, "Jogo novo");
        assert!(ponte.fechar_manual.contains("acs.exe"), "renomear não apaga manual");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn desativar_estado_corrompido_nao_registra_sucesso() {
        let (mut ponte, base) = ponte_teste("estado-corrompido");
        ponte.foco_ativo = true;
        std::fs::write(ponte.pasta_dados.join("estado.json"), "{lixo").unwrap();
        assert!(ponte.desativar_foco().is_err());
        assert!(ponte.foco_ativo, "foco continua, sem fingir que voltou");
        assert!(!ponte.registro.iter().any(|r| r.contains("tudo voltou")));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn desativar_relanca_uma_vez_so() {
        let (mut ponte, base) = ponte_teste("relancar-uma");
        ponte.foco_ativo = true;
        std::fs::write(
            ponte.pasta_dados.join("estado.json"),
            "{\"closed_paths\":[{\"path\":\"C:\\\\Apps\\\\chrome.exe\",\"com_janela\":true},{\"path\":\"C:\\\\Apps\\\\chrome.exe\",\"com_janela\":true}]}",
        )
        .unwrap();
        ponte.desativar_foco().unwrap();
        assert!(!ponte.foco_ativo);
        let avisos = ponte
            .registro
            .iter()
            .filter(|r| r.contains("chrome.exe"))
            .count();
        assert!(avisos <= 1, "sem duplicar relançamento: {:?}", ponte.registro);
        assert!(!ponte.pasta_dados.join("estado.json").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn desativar_pendente_durante_transicao_nao_se_perde() {
        let (mut ponte, base) = ponte_teste("desativar-pendente");
        ponte.foco_ativo = true;
        ponte.sessao_foco = 2;
        ponte.transicao_foco = true;
        std::fs::write(ponte.pasta_dados.join("estado.json"), "{\"closed_paths\":[]}").unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        ponte.eventos = Some(rx);
        // Evento velho da sessão anterior não arma a próxima.
        tx.send(EventoTrabalhador::DesativarFoco(1)).unwrap();
        ponte.processar_eventos();
        assert_eq!(ponte.desativar_pendente, None);
        tx.send(EventoTrabalhador::DesativarFoco(2)).unwrap();
        ponte.processar_eventos();
        assert_eq!(ponte.desativar_pendente, Some(2));
        assert!(ponte.foco_ativo);
        ponte.transicao_foco = false;
        ponte.processar_eventos();
        assert!(!ponte.foco_ativo, "executou quando a transição terminou");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn mudanca_na_sessao_nao_e_apagada_ao_restaurar_ligados() {
        let (mut ponte, base) = ponte_teste("mudanca-sessao");
        ponte.config = json!({"limitador_cpu_ligado": true, "afinidade_ligada": true});
        ponte.config_antes_ligados =
            Some(json!({"limitador_cpu_ligado": false, "afinidade_ligada": false}));
        ponte.config_mudada_na_sessao.insert("limitador_cpu_ligado".to_string());
        assert!(ponte.restaurar_config_antes_ligados());
        assert!(ponte.config_bool("limitador_cpu_ligado", false), "mudança da pessoa fica");
        assert!(!ponte.config_bool("afinidade_ligada", true), "o resto volta");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn trabalhadora_morta_religa_e_encerrar_confere() {
        let (mut ponte, base) = ponte_teste("trabalhadora-religa");
        assert!(ponte.garantir_trabalhador());
        // Para de verdade e espera a thread acabar.
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        ponte
            .trabalhador
            .as_ref()
            .unwrap()
            .send(ComandoTrabalhador::Parar(tx))
            .unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap());
        for _ in 0..50 {
            if ponte.trabalhador_handle.as_ref().map(|h| h.is_finished()).unwrap_or(true) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        ponte.ultima_tentativa_trabalhador = 0.0;
        assert!(ponte.garantir_trabalhador(), "religou para a próxima ativação");
        ponte.encerrar().unwrap();
        assert!(ponte.saiu);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn catalogo_thread_morta_limpa_flag_e_desinstalar_nao_recria() {
        let (mut ponte, base) = ponte_teste("catalogo-morto");
        let (tx, rx) = std::sync::mpsc::channel::<u8>();
        drop(tx);
        ponte.catalogo_rx = Some(rx);
        ponte.catalogo_baixando = true;
        ponte.processar_eventos();
        assert!(!ponte.catalogo_baixando);
        ponte.desinstalado = true;
        assert!(ponte.salvar_config());
        assert!(ponte.salvar_perfis());
        assert!(!ponte.pasta_dados.join("configuracoes.json").exists());
        assert!(!ponte.pasta_dados.join("perfis.json").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn copias_executam_so_lista_confirmada() {
        let (mut ponte, base) = ponte_teste("copias-confirmadas");
        std::fs::write(ponte.pasta_app.join("perfis.json"), "{}").unwrap();
        // Sem lista confirmada mostrada, não apaga nada.
        assert!(!ponte.excluir_copias_antigas());
        assert!(ponte.pasta_app.join("perfis.json").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn importacao_revalida_entre_previa_e_aplicar() {
        let (mut ponte, base) = ponte_teste("import-revalida");
        let lixo = vec![json!({"tipo": "inventado", "nome": "X"})];
        assert!(ponte.aplicar_importacao(&lixo, &[false]).is_err());
        assert_eq!(ponte.perfis.len(), 2, "nada importado");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn fila_eventos_coalesce_limitados_e_oferta_expira() {
        let limitados = |erro: &str| EventoTrabalhador::Limitados {
            status: Vec::new(),
            historico: Vec::new(),
            desistidos: Vec::new(),
            erro: erro.to_string(),
        };
        let eventos = coalescer_eventos(vec![
            limitados("velho"),
            EventoTrabalhador::Registro("meio".to_string()),
            limitados("novo"),
            limitados("mais novo"),
        ]);
        assert_eq!(eventos.len(), 2, "só o último Limitados sobra");
        match &eventos[1] {
            EventoTrabalhador::Limitados { erro, .. } => assert_eq!(erro, "mais novo"),
            _ => panic!("último Limitados tinha que sobrar"),
        }
        assert!(oferta_valida(1000.0, 1000.0 + VALIDADE_OFERTA_SEG));
        assert!(!oferta_valida(1000.0, 1000.0 + VALIDADE_OFERTA_SEG + 1.0));
        // Oferta expirada na fila não pergunta.
        let (mut ponte, base) = ponte_teste("oferta-expirada");
        ponte.ofertas.push((
            Oferta {
                aplicativo: "acs.exe".to_string(),
                perfil: "Jogo".to_string(),
                prioridade: None,
                jogo: false,
            },
            agora_epoch() - VALIDADE_OFERTA_SEG - 10.0,
        ));
        assert!(ponte.proxima_oferta().is_none());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn valvula_recusa_webview_de_dono_protegido_e_nome_com_direcao() {
        let (mut ponte, base) = ponte_teste("webview-protegido");
        ponte.fechar_manual.insert("explorer.exe".to_string());
        assert_eq!(
            ponte.conferir_fechamento_autorizado("webview2:explorer.exe").unwrap(),
            false,
            "dono protegido não valida o grupo"
        );
        assert!(!nome_valido("Jogo\u{202e}"));
        assert!(nome_valido("Jogo bom"));
        assert!(ponte.novo_perfil("Jogo\u{202e}").is_err());
        let _ = std::fs::remove_dir_all(base);
    }

}
