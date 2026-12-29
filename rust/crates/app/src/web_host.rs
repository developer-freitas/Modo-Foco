//! Host da interface React: janela tao + WebView2 (wry) ligando o
//! front end embutido (`frontend/dist-single/index.html`) à ponte real.
//!
//! Nenhuma regra de produto mora aqui: estado, fechamento, válvula,
//! limitador, atualização e arquivos são da ponte/núcleo/win, iguais
//! à janela Win32 antiga (`win_ui`, ainda no código). Este módulo só
//! traduz o contrato IPC do protótipo:
//!
//! - JS chama `window.ipc.postMessage(JSON {id, cmd, args})`;
//! - o Rust responde com `window.__mf_resolve(id, {ok, result})` ou
//!   `{ok: false, error}`;
//! - o front end faz polling de `get_state` (1s) e cada mutação
//!   devolve o snapshot novo.
//!
//! Bandeja (ícones ocultos), Ctrl+Alt+F, diálogos de arquivo/pasta e
//! confirmações são reusados da crate `win` e do `win_ui`, sem
//! redesenho. Fechar no X / minimizar seguem `fechar_ocultos` /
//! `minimizar_ocultos` da configuração, igual ao produto.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use modo_foco_core::data::EtapaAssistente;
use modo_foco_core::limiter::formatar_percent;
use modo_foco_core::version::{
    update_due, update_interval_minutes, update_silenced, version_parts, UPDATE_INTERVALS,
};
use modo_foco_win::{AtalhoGlobal, Bandeja, EventoBandeja};
use serde_json::{json, Map, Value};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Window, WindowBuilder};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, ICON_BIG, ICON_SMALL, WM_SETICON};

use crate::atualizacao::{self, AtualizacaoDisponivel};
use crate::ponte::{linhas_status_cpu, EstadoPonte, Oferta};
use crate::textos::{SITE, VERSAO};
use crate::win_ui::{
    dialogo_abrir_arquivo, dialogo_botoes, dialogo_pasta, icone_aplicativo, mensagem,
    perguntar_sim_nao, ICONE_BYTES,
};

/// HTML do front end, embutido no executável (arquivo único do build
/// do frontend; em desenvolvimento pode ser o placeholder mínimo).
const HTML: &str = include_str!("../frontend/dist-single/index.html");

/// Estado do host: a ponte (dona da regra) mais o que é só da
/// apresentação (assistente esperando, oferta esperando resposta,
/// importação esperando decisão, atualização conferida).
struct Host {
    ponte: EstadoPonte,
    bandeja: Option<Bandeja>,
    _atalho: Option<AtalhoGlobal>,
    eventos_bandeja: Vec<Receiver<EventoBandeja>>,
    assistente: Option<Vec<&'static EtapaAssistente>>,
    assistente_concluido: bool,
    atalho_respondido: bool,
    copias_respondidas: bool,
    copias_cache: Option<Vec<String>>,
    oferta: Option<Oferta>,
    importacao_pendente: Option<Vec<Value>>,
    atualizacao_rx: Option<Receiver<Option<AtualizacaoDisponivel>>>,
    atualizacao_disponivel: Option<AtualizacaoDisponivel>,
    atualizacao_abertura: bool,
    ultima_conferencia: f64,
    foco_na_bandeja: bool,
    /// "Personalizado" escolhido na tela sem mudar os minutos ainda:
    /// a ponte só guarda minutos, então a opção vive na sessão.
    intervalo_opcao_sessao: Option<String>,
    sair: bool,
}

pub fn executar() -> Result<(), String> {
    let ponte = EstadoPonte::carregar();
    // Ícone da bandeja: arquivo real do aplicativo na pasta de dados,
    // igual à janela antiga.
    let caminho_icone = ponte.pasta_dados.join("modo_foco.ico");
    if std::fs::read(&caminho_icone)
        .map(|b| b != ICONE_BYTES)
        .unwrap_or(true)
    {
        let _ = std::fs::write(&caminho_icone, ICONE_BYTES);
    }
    let pasta_webview = ponte.pasta_dados.join("webview2");
    let foco_ativo = ponte.foco_ativo;

    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let janela = WindowBuilder::new()
        .with_title("Modo Foco")
        .with_inner_size(LogicalSize::new(760.0, 680.0))
        .with_min_inner_size(LogicalSize::new(520.0, 560.0))
        .build(&event_loop)
        .map_err(|_| "Não consegui abrir a janela do Modo Foco.".to_string())?;
    let hwnd = HWND(janela.hwnd() as *mut std::ffi::c_void);
    if let Some(icone) = icone_aplicativo() {
        // SAFETY: janela viva; ícone do próprio aplicativo.
        unsafe {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(icone.0 as isize)),
            );
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(icone.0 as isize)),
            );
        }
    }

    let mut contexto = wry::WebContext::new(Some(pasta_webview));
    let webview = wry::WebViewBuilder::new_with_web_context(&mut contexto)
        .with_html(HTML)
        .with_background_color((13, 17, 23, 255))
        .with_ipc_handler(move |requisicao| {
            let _ = proxy.send_event(requisicao.into_body());
        })
        .build(&janela)
        .map_err(|erro| {
            format!(
                "Não consegui abrir a tela do Modo Foco (WebView2). \
                 Confira se o Microsoft Edge WebView2 está instalado. ({erro})"
            )
        })?;

    let mut host = Host {
        ponte,
        bandeja: None,
        _atalho: None,
        eventos_bandeja: Vec::new(),
        assistente: None,
        assistente_concluido: false,
        atalho_respondido: false,
        copias_respondidas: false,
        copias_cache: None,
        oferta: None,
        importacao_pendente: None,
        atualizacao_rx: None,
        atualizacao_disponivel: None,
        atualizacao_abertura: false,
        ultima_conferencia: 0.0,
        foco_na_bandeja: foco_ativo,
        intervalo_opcao_sessao: None,
        sair: false,
    };
    // Bandeja com ícone real + atalho global Ctrl+Alt+F, reusados.
    if let Some((bandeja, rx)) = Bandeja::criar(Some(&caminho_icone), foco_ativo) {
        host.bandeja = Some(bandeja);
        host.eventos_bandeja.push(rx);
    }
    if let Some((atalho, rx)) = AtalhoGlobal::criar() {
        host._atalho = Some(atalho);
        host.eventos_bandeja.push(rx);
    }
    // Conferência de atualização ao abrir (pergunta sem silenciar),
    // em thread para a rede não travar a janela, igual ao produto.
    host.conferir_atualizacao(true);

    let mut ultimo_tick = Instant::now() - Duration::from_millis(300);
    event_loop.run(move |evento, _, fluxo| {
        *fluxo = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(250));
        match evento {
            Event::UserEvent(mensagem_ipc) => {
                responder_ipc(&mut host, &janela, &webview, &mensagem_ipc);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let (_, fechar_ocultos) = host.ponte.comportamento_janela();
                if fechar_ocultos {
                    // Continua rodando nos ícones ocultos.
                    janela.set_visible(false);
                } else {
                    host.sair_de_verdade(hwnd);
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => host.minimizar_para_ocultos(&janela),
            _ => {}
        }
        if ultimo_tick.elapsed() >= Duration::from_millis(250) {
            ultimo_tick = Instant::now();
            host.tick(&janela, &webview, hwnd);
        }
        if host.sair || host.ponte.saiu {
            *fluxo = ControlFlow::Exit;
        }
    })
}

/// Traduz uma mensagem IPC e responde pelo `__mf_resolve`.
fn responder_ipc(host: &mut Host, janela: &Window, webview: &wry::WebView, mensagem: &str) {
    let pedido: Value = serde_json::from_str(mensagem).unwrap_or(Value::Null);
    let id = pedido.get("id").cloned().unwrap_or(Value::Null);
    let comando = pedido
        .get("cmd")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let args = pedido.get("args").cloned().unwrap_or_else(|| json!({}));
    let hwnd = HWND(janela.hwnd() as *mut std::ffi::c_void);
    let resposta = match host.executar_comando(hwnd, &comando, &args) {
        Ok(resultado) => json!({ "ok": true, "result": resultado }),
        Err(erro) => json!({ "ok": false, "error": erro }),
    };
    let script = format!("window.__mf_resolve({id}, {resposta})");
    let _ = webview.evaluate_script(&script);
}

impl Host {
    /// Timer de 250ms: eventos da trabalhadora, bandeja/atalho, sinal
    /// de segunda instância, atualização periódica e ofertas.
    fn tick(&mut self, janela: &Window, webview: &wry::WebView, hwnd: HWND) {
        self.ponte.processar_eventos();
        self.sincronizar_bandeja();
        self.minimizar_para_ocultos(janela);

        let mut empurrar_estado = false;
        let mut eventos: Vec<EventoBandeja> = Vec::new();
        for rx in &self.eventos_bandeja {
            while let Ok(evento) = rx.try_recv() {
                eventos.push(evento);
            }
        }
        for evento in eventos {
            match evento {
                EventoBandeja::Abrir => mostrar_janela(janela),
                EventoBandeja::Configuracoes => {
                    mostrar_janela(janela);
                    // Gancho opcional do front end; sem ele, só abre.
                    let _ = webview.evaluate_script(
                        "window.__mf_navigate && window.__mf_navigate('config')",
                    );
                }
                EventoBandeja::AlternarFoco => {
                    self.alternar_foco_confirmando(hwnd);
                    empurrar_estado = true;
                }
                EventoBandeja::Sair => self.sair_de_verdade(hwnd),
            }
        }

        // Segunda instância pediu para mostrar a janela.
        let sinal = self.ponte.pasta_dados.join("mostrar-janela.txt");
        if sinal.exists() {
            let _ = std::fs::remove_file(&sinal);
            mostrar_janela(janela);
        }

        // Atualização conferida em thread.
        if let Some(rx) = &self.atualizacao_rx {
            if let Ok(resultado) = rx.try_recv() {
                self.atualizacao_rx = None;
                if let Some(disponivel) = resultado {
                    self.receber_atualizacao(disponivel);
                    empurrar_estado = true;
                }
            }
        }
        if !self.ponte.foco_ativo
            && !self.ponte.atualizando
            && self.atualizacao_rx.is_none()
            && self.ponte.config_bool("perguntar_atualizacao_aberto", true)
            && update_due(
                self.ultima_conferencia,
                crate::ponte::agora_epoch(),
                update_interval_minutes(&self.ponte.config),
            )
        {
            self.conferir_atualizacao(false);
        }

        // Oferta de vínculo/jogo: uma de cada vez, sem assistente nem
        // pergunta inicial na frente, e nunca durante o foco.
        if self.oferta.is_none() && !self.ponte.foco_ativo && !self.pergunta_inicial_pendente() {
            if let Some(oferta) = self.ponte.proxima_oferta() {
                self.oferta = Some(oferta);
                mostrar_janela(janela);
                empurrar_estado = true;
            }
        }
        if empurrar_estado {
            let snapshot = self.snapshot();
            let _ = webview.evaluate_script(&format!("window.__mf_state && window.__mf_state({snapshot})"));
        }
    }

    fn sincronizar_bandeja(&mut self) {
        if self.foco_na_bandeja != self.ponte.foco_ativo {
            self.foco_na_bandeja = self.ponte.foco_ativo;
            if let Some(bandeja) = &self.bandeja {
                bandeja.definir_foco_ativo(self.ponte.foco_ativo);
            }
        }
    }

    /// Minimizar vai para os ícones ocultos se a configuração mandar.
    /// O tao não entrega evento de minimizar: confere o estado no
    /// redimensionar e no tick.
    fn minimizar_para_ocultos(&self, janela: &Window) {
        let (minimizar_ocultos, _) = self.ponte.comportamento_janela();
        if minimizar_ocultos && janela.is_minimized() {
            janela.set_visible(false);
            janela.set_minimized(false);
        }
    }

    /// Alterna o foco com confirmação do que vai fechar (bandeja e
    /// Ctrl+Alt+F), igual à janela antiga, sem abrir a janela à força.
    fn alternar_foco_confirmando(&mut self, hwnd: HWND) {
        if self.ponte.foco_ativo {
            self.ponte.desativar_foco();
            self.sincronizar_bandeja();
            return;
        }
        match self.ponte.o_que_vai_fechar() {
            Ok(nomes) => {
                if !nomes.is_empty() {
                    let lista = nomes
                        .iter()
                        .take(25)
                        .map(|n| format!("- {n}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let extra = if nomes.len() > 25 {
                        format!("\n... e mais {}", nomes.len() - 25)
                    } else {
                        String::new()
                    };
                    let aviso_webview = if nomes.iter().any(|n| n.starts_with("WebView2")) {
                        "\nAviso: páginas dentro de aplicativos (WebView2) fecham junto \
                         com o aplicativo principal, nunca sozinhas com ele aberto."
                    } else {
                        ""
                    };
                    if !perguntar_sim_nao(
                        hwnd,
                        "Ativar foco",
                        &format!(
                            "Fechar estes aplicativos?\n\n{lista}{extra}{aviso_webview}\n\n\
                             Quem tiver trabalho não salvo vai pedir para salvar antes."
                        ),
                    ) {
                        return;
                    }
                }
                if let Err(erro) = self.ponte.ativar_foco() {
                    mensagem(hwnd, "Modo Foco", &erro);
                }
                self.sincronizar_bandeja();
            }
            Err(erro) => mensagem(hwnd, "Modo Foco", &erro),
        }
    }

    fn sair_de_verdade(&mut self, hwnd: HWND) {
        if self.ponte.foco_ativo {
            if !perguntar_sim_nao(
                hwnd,
                "Modo Foco",
                "O foco está ativo. Desativar o foco, restaurando tudo, e sair?",
            ) {
                return;
            }
            self.ponte.desativar_foco();
        }
        self.ponte.encerrar();
        self.sair = true;
    }

    // ---- atualização ---------------------------------------------

    fn conferir_atualizacao(&mut self, abertura: bool) {
        self.atualizacao_abertura = abertura;
        self.ultima_conferencia = crate::ponte::agora_epoch();
        let (tx, rx) = std::sync::mpsc::channel();
        self.atualizacao_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(atualizacao::conferir());
        });
    }

    /// Guarda a versão nova para o front end perguntar (nunca rouba
    /// tela durante o foco; silêncio da versão vale fora da abertura).
    fn receber_atualizacao(&mut self, disponivel: AtualizacaoDisponivel) {
        if version_parts(&disponivel.versao) <= version_parts(VERSAO) {
            return;
        }
        if !self.atualizacao_abertura
            && update_silenced(&self.ponte.config, &disponivel.versao)
        {
            return;
        }
        self.atualizacao_disponivel = Some(disponivel);
    }

    fn versao_disponivel(&self) -> Option<String> {
        if self.ponte.foco_ativo {
            return None; // aviso espera o foco desativar
        }
        self.atualizacao_disponivel
            .as_ref()
            .filter(|d| version_parts(&d.versao) > version_parts(VERSAO))
            .map(|d| d.versao.clone())
    }
}

fn mostrar_janela(janela: &Window) {
    janela.set_visible(true);
    janela.set_minimized(false);
    janela.set_focus();
}

// ---- snapshot ------------------------------------------------------

impl Host {
    /// Assistente desta abertura; durante o foco ele espera, igual ao
    /// cartão da janela antiga.
    fn garantir_assistente(&mut self) {
        if self.assistente_concluido || self.assistente.is_some() || self.ponte.foco_ativo {
            return;
        }
        let itens = self.ponte.itens_assistente();
        if itens.is_empty() {
            self.assistente_concluido = true;
        } else {
            self.assistente = Some(itens);
        }
    }

    fn pergunta_atalho_pendente(&self) -> bool {
        self.assistente_concluido
            && !self.atalho_respondido
            && !self.ponte.nao_perguntar_atalho()
            && !self.ponte.atalho_existe()
    }

    fn copias_antigas(&mut self) -> Vec<String> {
        if !self.assistente_concluido
            || self.pergunta_atalho_pendente()
            || self.copias_respondidas
            || self.ponte.foco_ativo
        {
            return Vec::new();
        }
        if self.copias_cache.is_none() {
            self.copias_cache = Some(self.ponte.copias_antigas_pendentes());
        }
        self.copias_cache.clone().unwrap_or_default()
    }

    fn pergunta_inicial_pendente(&mut self) -> bool {
        self.garantir_assistente();
        self.assistente.is_some()
            || self.pergunta_atalho_pendente()
            || !self.copias_antigas().is_empty()
    }

    fn snapshot(&mut self) -> Value {
        self.garantir_assistente();
        let copias_antigas = self.copias_antigas();
        let pergunta_atalho = self.pergunta_atalho_pendente();
        let atualizacao_disponivel = self.versao_disponivel();
        let ponte = &self.ponte;

        let mut perfis = Map::new();
        for (nome, aplicativos) in &ponte.perfis {
            perfis.insert(nome.clone(), json!(aplicativos));
        }

        let grupos: Vec<Value> = ponte
            .listar_aplicativos()
            .iter()
            .map(|linha| {
                let is_webview = linha.lower.starts_with("webview2:");
                let dono = linha
                    .lower
                    .strip_prefix("webview2:")
                    .unwrap_or("")
                    .to_string();
                let orfao = is_webview && (dono.is_empty() || dono == "orfa");
                let helpers: Vec<Value> = linha
                    .filhos
                    .iter()
                    .map(|filho| ajudante_json(filho, linha, &ponte.marcados))
                    .collect();
                json!({
                    "lower": linha.lower,
                    "name": linha.nome,
                    "memoryMb": linha.memoria_mb,
                    "checked": linha.marcado,
                    "locked": linha.travado,
                    "isWebview": is_webview,
                    "owner": if orfao { String::new() } else { dono },
                    "orphan": orfao,
                    "helpers": helpers,
                })
            })
            .collect();

        let ram = ponte.ram_status().map(|ram| {
            json!({
                "usedGb": ram.usado_gb,
                "totalGb": ram.total_gb,
                "freeGb": ram.livre_gb,
            })
        });

        let cpu_history = linhas_status_cpu(
            &ponte.limitados_status,
            &ponte.desistidos,
            ponte.foco_ativo,
            ponte.limitador_ligado(),
            &ponte.erro_limitador,
            &ponte.limitados_historico,
        );

        let wizard = self.assistente.as_ref().map(|itens| {
            json!({
                "items": itens.iter().map(|item| json!({
                    "tab": item.aba,
                    "title": item.titulo,
                    "body": item.texto,
                })).collect::<Vec<_>>(),
            })
        });

        let oferta = self.oferta.as_ref().map(|oferta| {
            json!({
                "appName": oferta.aplicativo,
                "profile": oferta.perfil,
                "priority": oferta.prioridade,
                "jogo": oferta.jogo,
            })
        });

        json!({
            "version": VERSAO,
            "focusActive": ponte.foco_ativo,
            "activeProfile": ponte.perfil_atual,
            "profiles": Value::Object(perfis),
            "groups": grupos,
            "ram": ram,
            "logLines": ponte.registro,
            "cpuHistoryLines": cpu_history,
            "priority": {
                "profiles": ponte.dados_prioridade.get("profiles").cloned().unwrap_or_else(|| json!({})),
                "links": ponte.dados_prioridade.get("links").cloned().unwrap_or_else(|| json!({})),
                "selected": ponte.prioridade_selecionada(),
                "checked": ponte.ligacoes_prioridade(),
                "levels": ponte.niveis_prioridade(),
            },
            "config": self.config_json(),
            "wizard": wizard,
            "shortcutPrompt": pergunta_atalho,
            "oldCopies": copias_antigas,
            "offer": oferta,
            "updating": ponte.atualizando,
            "physicalCores": ponte.nucleos_fisicos(),
            // Extras além do contrato, para o front end reagir no
            // polling: versão nova esperando pergunta (fora do foco)
            // e avisos da válvula ainda não mostrados.
            "updateAvailable": atualizacao_disponivel,
            "pendingWarnings": ponte.pendentes,
        })
    }

    /// Todas as chaves do `AppConfig` do protótipo, com os padrões do
    /// produto quando a chave ainda não existe no arquivo.
    fn config_json(&self) -> Value {
        let ponte = &self.ponte;
        let (opcao_limitador, _teto, personalizado) = ponte.teto_limitador();
        let minutos = update_interval_minutes(&ponte.config);
        let intervalo_opcao = if let Some(opcao) = &self.intervalo_opcao_sessao {
            opcao.clone()
        } else if UPDATE_INTERVALS.contains(&minutos) {
            minutos.to_string()
        } else {
            "Personalizado".to_string()
        };
        let vinculos: Map<String, Value> = ponte
            .vinculos
            .iter()
            .map(|(exe, perfil)| (exe.clone(), json!(perfil)))
            .collect();
        json!({
            "reabrir_fechadas": ponte.config_bool("reabrir_fechadas", true),
            "restaurar_ao_fechar_jogo": ponte.config_bool("restaurar_ao_fechar_jogo", false),
            "ativar_ao_abrir_jogo": ponte.config_bool("ativar_ao_abrir_jogo", false),
            "perguntar_atualizacao_aberto": ponte.config_bool("perguntar_atualizacao_aberto", true),
            "intervalo_atualizacao_minutos": minutos,
            "intervalo_opcao": intervalo_opcao,
            "limitador_ram_mb": ponte.config.get("limitador_ram_mb").and_then(|v| v.as_f64()).unwrap_or(0.0),
            "fechar_ocultos": ponte.comportamento_janela().1,
            "minimizar_ocultos": ponte.comportamento_janela().0,
            "limitador_cpu_ligado": ponte.limitador_ligado(),
            "limitador_cpu_opcao": opcao_limitador,
            "limitador_cpu_personalizado_percent": formatar_percent(personalizado),
            "limitador_cpu_gatilho_seg": ponte.espera_limitador().to_string(),
            "afinidade_ligada": ponte.afinidade_ligada(),
            "afinidade_nucleos_fundo": ponte.nucleos_fundo(),
            "prioridade_disco_ligada": ponte.disco_ligado(),
            "valvula_escape_ligada": ponte.valvula_ligada(),
            "valvula_cpu_propria_percent": formatar_percent(ponte.valvula_limite_cpu()),
            "vinculos_processo": Value::Object(vinculos),
            "valvula_registro": ponte.config.get("valvula_registro").and_then(|v| v.as_array()).map(|itens| itens.iter().map(|item| json!({
                "quando": crate::ponte::data_hora_local(item.get("quando").and_then(|v| v.as_f64()).unwrap_or(0.0)),
                "motivo": item.get("motivo").and_then(|v| v.as_str()).unwrap_or(""),
            })).collect::<Vec<_>>()).unwrap_or_default(),
        })
    }
}

/// Filho da lista: a ponte entrega texto pronto
/// (`↳ nome  -  123 MB  -  vai junto (...)`); nome e memória saem
/// dele. Sem casar o formato, nome é o texto e memória é zero.
fn ajudante_json(texto: &str, pai: &crate::ponte::LinhaAplicativo, marcados: &BTreeSet<String>) -> Value {
    let limpo = texto.trim_start_matches('↳').trim();
    let partes: Vec<&str> = limpo.split("  -  ").collect();
    let nome = partes.first().copied().unwrap_or(limpo).trim().to_string();
    let memoria_mb = partes
        .get(1)
        .and_then(|p| p.trim().strip_suffix("MB"))
        .and_then(|n| n.trim().replace(',', ".").parse::<f64>().ok())
        .unwrap_or(0.0);
    let lower = nome.to_lowercase();
    let marcado_direto = marcados.contains(&lower);
    let checked = marcado_direto || pai.marcado || pai.travado;
    json!({
        "lower": lower,
        "name": nome,
        "memoryMb": memoria_mb,
        "checked": checked,
        "locked": checked && !marcado_direto,
    })
}

// ---- comandos ------------------------------------------------------

impl Host {
    fn executar_comando(&mut self, hwnd: HWND, comando: &str, args: &Value) -> Result<Value, String> {
        // Eventos da trabalhadora entram antes de qualquer leitura ou
        // mutação (o polling de get_state é o relógio da tela).
        self.ponte.processar_eventos();
        let resultado = match comando {
            "get_state" => return Ok(self.snapshot()),
            "focus_preview" => {
                if let Some(perfil) = texto(args, &["profile", "perfil", "name"]) {
                    self.ponte.selecionar_perfil(&perfil);
                }
                let nomes = self.ponte.o_que_vai_fechar()?;
                return Ok(json!({ "willClose": nomes }));
            }
            "update_check" => {
                if self.atualizacao_rx.is_none() {
                    // Conferência pedida na mão pergunta mesmo com a
                    // versão silenciada, igual à da abertura.
                    self.conferir_atualizacao(true);
                }
                let disponivel = self.versao_disponivel();
                return Ok(json!({
                    "available": disponivel,
                    "version": disponivel,
                    "checking": self.atualizacao_rx.is_some(),
                }));
            }
            "import_profile" => return self.importar_perfil(hwnd),
            _ => self.mutacao(hwnd, comando, args),
        };
        resultado?;
        self.sincronizar_bandeja();
        Ok(self.snapshot())
    }

    fn mutacao(&mut self, hwnd: HWND, comando: &str, args: &Value) -> Result<(), String> {
        match comando {
            "select_profile" => {
                let nome = nome_obrigatorio(args)?;
                if !self.ponte.nomes_perfis().iter().any(|n| n == &nome) {
                    return Err(format!("Perfil \"{nome}\" não existe."));
                }
                self.ponte.selecionar_perfil(&nome);
            }
            "save_profile" => self.ponte.salvar_perfil_atual(),
            "new_profile" => self.ponte.novo_perfil(&nome_obrigatorio(args)?)?,
            "delete_profile" => {
                if let Some(nome) = texto(args, &["name", "profile", "perfil"]) {
                    if nome != self.ponte.perfil_atual {
                        self.ponte.selecionar_perfil(&nome);
                    }
                }
                self.ponte.excluir_perfil_atual()?;
            }
            "toggle_app" => {
                let lower = texto(args, &["lower", "app", "name"])
                    .ok_or("Faltou o aplicativo para marcar.")?;
                let marcar = bool_arg(args, &["checked", "marcado"]).unwrap_or(true);
                self.ponte.alternar_marcacao(&lower.to_lowercase(), marcar);
            }
            "bind" => {
                let aplicativo = texto(args, &["app", "exe", "name", "texto", "text"])
                    .ok_or("Escreva o nome do aplicativo, tipo jogo.exe.")?;
                let perfil = texto(args, &["profile", "perfil"])
                    .unwrap_or_else(|| self.ponte.perfil_atual.clone());
                self.ponte.vincular(&aplicativo, &perfil)?;
            }
            "unbind" => {
                let aplicativo = texto(args, &["app", "exe", "name", "texto", "text"])
                    .ok_or("Faltou o aplicativo do vínculo.")?;
                self.ponte.remover_vinculo(&exe_normalizado(&aplicativo));
            }
            "activate" => {
                if let Some(perfil) = texto(args, &["profile", "perfil", "name"]) {
                    if perfil != self.ponte.perfil_atual {
                        if !self.ponte.nomes_perfis().iter().any(|n| n == &perfil) {
                            return Err(format!("Perfil \"{perfil}\" não existe."));
                        }
                        self.ponte.selecionar_perfil(&perfil);
                    }
                }
                // Prioridade da sessão, nos mesmos campos que a oferta
                // aceita usa (prioridade_sessao + seleção), sem
                // aplicativo vinculado.
                let mut prioridade_aplicada = false;
                if let Some(prioridade) = args.get("priority") {
                    match prioridade.as_str() {
                        Some(nome) => {
                            if !self.ponte.nomes_prioridade().iter().any(|n| n == nome) {
                                return Err(format!(
                                    "Perfil de prioridade \"{nome}\" não existe."
                                ));
                            }
                            self.ponte.prioridade_sessao = Some(Some(nome.to_string()));
                            self.ponte.selecionar_prioridade(nome);
                        }
                        None => self.ponte.prioridade_sessao = Some(None),
                    }
                    prioridade_aplicada = true;
                }
                if let Err(erro) = self.ponte.ativar_foco() {
                    if prioridade_aplicada {
                        self.ponte.prioridade_sessao = None;
                    }
                    return Err(erro);
                }
            }
            "deactivate" => self.ponte.desativar_foco(),
            "select_priority" => {
                let nome = nome_obrigatorio(args)?;
                if !self.ponte.nomes_prioridade().iter().any(|n| n == &nome) {
                    return Err(format!("Perfil de prioridade \"{nome}\" não existe."));
                }
                self.ponte.selecionar_prioridade(&nome);
            }
            "save_priority" => {
                let niveis = niveis_arg(args);
                let visiveis: BTreeSet<String> = match args.get("visible") {
                    Some(Value::Array(itens)) => itens
                        .iter()
                        .filter_map(|i| i.as_str().map(|s| s.to_lowercase()))
                        .collect(),
                    _ => self
                        .ponte
                        .listar_aplicativos()
                        .iter()
                        .map(|l| l.lower.clone())
                        .collect(),
                };
                self.ponte.salvar_prioridade(&niveis, &visiveis);
            }
            "new_priority" => self.ponte.novo_perfil_prioridade(&nome_obrigatorio(args)?)?,
            "delete_priority" => {
                if let Some(nome) = texto(args, &["name", "profile", "perfil"]) {
                    if nome != self.ponte.prioridade_selecionada() {
                        self.ponte.selecionar_prioridade(&nome);
                    }
                }
                self.ponte.excluir_prioridade_selecionada()?;
            }
            "toggle_priority_link" => {
                let perfil = texto(args, &["profile", "perfil", "name"])
                    .ok_or("Faltou o perfil de foco da ligação.")?;
                let ligar = bool_arg(args, &["checked", "linked", "ligado"]).unwrap_or_else(|| {
                    !self.ponte.ligacoes_prioridade().iter().any(|n| n == &perfil)
                });
                self.ponte.alternar_ligacao_prioridade(&perfil, ligar);
            }
            "apply_priority" => {
                let niveis = niveis_arg(args);
                self.ponte.aplicar_prioridade_agora(&niveis);
            }
            "update_config" => {
                let patch = args.get("patch").unwrap_or(args);
                self.aplicar_patch_config(patch)?;
            }
            "export_profiles" => return self.exportar_perfis(hwnd, args),
            "import_decide" => {
                let exportacoes = self
                    .importacao_pendente
                    .take()
                    .ok_or("Nenhuma importação esperando decisão.")?;
                if bool_arg(args, &["cancel", "cancelar"]).unwrap_or(false) {
                    return Ok(());
                }
                let substituicoes = substituicoes_arg(args, &exportacoes);
                self.ponte.aplicar_importacao(&exportacoes, &substituicoes);
            }
            "wizard_done" => {
                if let Some(itens) = self.assistente.take() {
                    self.ponte.concluir_assistente(&itens);
                }
                self.assistente_concluido = true;
            }
            // Extra além do contrato: botão "Reabrir o assistente
            // inicial" das Configurações.
            "wizard_reopen" => {
                self.assistente = Some(self.ponte.rever_assistente());
                self.assistente_concluido = false;
            }
            "shortcut" => {
                self.atalho_respondido = true;
                if bool_arg(args, &["dontAsk", "naoPerguntar"]).unwrap_or(false) {
                    self.ponte.definir_nao_perguntar_atalho();
                }
                if bool_arg(args, &["create", "criar"]).unwrap_or(false)
                    && !self.ponte.criar_atalho()
                {
                    return Err("Não consegui criar o atalho agora.".to_string());
                }
            }
            "old_copies" => {
                self.copias_respondidas = true;
                self.copias_cache = None;
                if bool_arg(args, &["delete", "excluir"]).unwrap_or(false) {
                    if !self.ponte.excluir_copias_antigas() {
                        return Err(
                            "Não consegui mandar as cópias antigas para a Lixeira."
                                .to_string(),
                        );
                    }
                } else {
                    self.ponte.manter_copias_antigas();
                }
            }
            "clear_data" => {
                self.ponte.limpar_dados()?;
                self.sair = true;
            }
            "uninstall" => {
                self.ponte.desinstalar()?;
                self.sair = true;
            }
            "exit" => {
                // A confirmação é da tela; aqui sai de verdade,
                // restaurando tudo se o foco estiver ativo.
                if self.ponte.foco_ativo {
                    self.ponte.desativar_foco();
                }
                self.ponte.encerrar();
                self.sair = true;
            }
            "open_site" => {
                modo_foco_win::abrir_caminho(SITE, None);
            }
            "accept_offer" => {
                let oferta = self
                    .oferta
                    .take()
                    .ok_or("Nenhuma oferta esperando resposta.")?;
                let perfil = texto(args, &["profile", "perfil"]).unwrap_or(oferta.perfil);
                let prioridade = match args.get("priority") {
                    Some(valor) => valor.as_str().map(|s| s.to_string()),
                    None => oferta.prioridade,
                };
                let aceita = Oferta {
                    aplicativo: oferta.aplicativo,
                    perfil,
                    prioridade,
                    jogo: oferta.jogo,
                };
                self.ponte.aceitar_oferta(&aceita)?;
            }
            "dismiss_offer" => {
                self.oferta = None;
            }
            "update_apply" => {
                let disponivel = self
                    .atualizacao_disponivel
                    .clone()
                    .ok_or("Nenhuma atualização conferida para aplicar.")?;
                if self.ponte.foco_ativo {
                    return Err("Desative o foco para atualizar.".to_string());
                }
                self.ponte.atualizando = true;
                self.ponte.registrar(
                    "Baixando a atualização. O Modo Foco fecha e reabre sozinho na versão nova.",
                );
                match atualizacao::baixar_e_trocar(&disponivel) {
                    Ok(()) => {
                        self.ponte.saiu = true;
                        self.sair = true;
                    }
                    Err(erro) => {
                        self.ponte.atualizando = false;
                        return Err(erro);
                    }
                }
            }
            "update_silence" => {
                let versao = texto(args, &["version", "versao"])
                    .or_else(|| {
                        self.atualizacao_disponivel
                            .as_ref()
                            .map(|d| d.versao.clone())
                    })
                    .ok_or("Faltou a versão para silenciar.")?;
                self.ponte.silenciar_atualizacao(&versao);
                self.atualizacao_disponivel = None;
            }
            outro => return Err(format!("Comando desconhecido: {outro}")),
        }
        Ok(())
    }

    /// Exportar: seletor de pasta nativo reusado da janela antiga,
    /// com a mesma pergunta substituir/guardar os dois em conflito.
    /// Cancelar o seletor não é erro: devolve o snapshot como está.
    fn exportar_perfis(&mut self, hwnd: HWND, args: &Value) -> Result<(), String> {
        let marcados = marcados_arg(args);
        if marcados.is_empty() {
            return Err("Marque pelo menos um perfil para exportar.".to_string());
        }
        let juntar = bool_arg(args, &["join", "juntar"]).unwrap_or(false);
        let Some(pasta) = dialogo_pasta(hwnd) else {
            return Ok(());
        };
        let mut substituir = false;
        if !juntar {
            let conflito = marcados.iter().any(|(tipo, nome)| {
                pasta
                    .join(crate::ponte::nome_arquivo_exportacao(tipo, nome))
                    .exists()
            });
            if conflito {
                match dialogo_botoes(
                    hwnd,
                    "Exportar perfil",
                    "Já existe arquivo com esse nome na pasta. Substituir ou guardar os dois?",
                    &["Substituir arquivos", "Guardar os dois", "Cancelar"],
                ) {
                    Some(0) => substituir = true,
                    Some(1) => {}
                    _ => return Ok(()),
                }
            }
        }
        self.ponte.exportar(&marcados, juntar, &pasta, substituir)?;
        Ok(())
    }

    /// Importar: seletor de arquivo nativo reusado; valida tudo antes
    /// de tocar em qualquer coisa. Nome duplicado guarda a importação
    /// no host e devolve a pergunta para a tela decidir.
    fn importar_perfil(&mut self, hwnd: HWND) -> Result<Value, String> {
        if self.ponte.foco_ativo {
            return Err("Desative o foco para importar perfil.".to_string());
        }
        let Some(caminho) = dialogo_abrir_arquivo(hwnd) else {
            return Ok(self.snapshot());
        };
        let exportacoes = self.ponte.validar_importacao_arquivo(&caminho)?;
        let itens: Vec<Value> = exportacoes
            .iter()
            .map(|exportacao| {
                let tipo = exportacao.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
                let nome = exportacao.get("nome").and_then(|v| v.as_str()).unwrap_or("");
                let existe = if tipo == "foco" {
                    self.ponte.nomes_perfis().iter().any(|n| n == nome)
                } else {
                    self.ponte.nomes_prioridade().iter().any(|n| n == nome)
                };
                json!({ "type": tipo, "name": nome, "exists": existe })
            })
            .collect();
        if itens.iter().any(|i| i["exists"].as_bool().unwrap_or(false)) {
            self.importacao_pendente = Some(exportacoes);
            return Ok(json!({ "needsDecision": { "items": itens } }));
        }
        let substituicoes = vec![false; exportacoes.len()];
        self.ponte.aplicar_importacao(&exportacoes, &substituicoes);
        Ok(self.snapshot())
    }

    /// Patch de configuração: cada chave vai para o setter da ponte
    /// que já existe. Grupos (limitador, fundo, válvula) mesclam com
    /// o valor atual, então mandar o objeto inteiro também funciona.
    /// Percentual aceita número ou texto com vírgula ("6,2").
    fn aplicar_patch_config(&mut self, patch: &Value) -> Result<(), String> {
        let Some(objeto) = patch.as_object() else {
            return Err("Configuração fora do padrão.".to_string());
        };

        for chave in [
            "reabrir_fechadas",
            "restaurar_ao_fechar_jogo",
            "ativar_ao_abrir_jogo",
            "perguntar_atualizacao_aberto",
            "fechar_ocultos",
            "minimizar_ocultos",
        ] {
            if let Some(valor) = objeto.get(chave).and_then(|v| v.as_bool()) {
                let padrao = matches!(
                    chave,
                    "reabrir_fechadas" | "perguntar_atualizacao_aberto" | "fechar_ocultos"
                );
                if self.ponte.config_bool(chave, padrao) != valor {
                    self.ponte.definir_config_bool(chave, valor);
                }
            }
        }

        if let Some(minutos) = objeto
            .get("intervalo_atualizacao_minutos")
            .and_then(numero)
        {
            let minutos = (minutos.round() as i64).clamp(1, 1440) as u64;
            self.intervalo_opcao_sessao = None;
            if update_interval_minutes(&self.ponte.config) != minutos {
                self.ponte.definir_intervalo_atualizacao(minutos);
            }
        } else if let Some(opcao) = objeto.get("intervalo_opcao") {
            // "Personalizado" sozinho não muda nada: os minutos vêm
            // na chave própria. Opção numérica vale como minutos.
            if let Some(minutos) = numero(opcao) {
                let minutos = (minutos.round() as i64).clamp(1, 1440) as u64;
                self.intervalo_opcao_sessao = None;
                if update_interval_minutes(&self.ponte.config) != minutos {
                    self.ponte.definir_intervalo_atualizacao(minutos);
                }
            } else if opcao.as_str() == Some("Personalizado") {
                self.intervalo_opcao_sessao = Some("Personalizado".to_string());
            }
        }

        if let Some(mb) = objeto.get("limitador_ram_mb").and_then(numero) {
            let mb = mb.max(0.0);
            let atual = self
                .ponte
                .config
                .get("limitador_ram_mb")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            if (atual - mb).abs() > f64::EPSILON {
                self.ponte.definir_ram_voltar(mb);
            }
        }

        // Limitador de CPU (grupo).
        if [
            "limitador_cpu_ligado",
            "limitador_cpu_opcao",
            "limitador_cpu_personalizado_percent",
            "limitador_cpu_gatilho_seg",
        ]
        .iter()
        .any(|chave| objeto.contains_key(*chave))
        {
            let (opcao_atual, _teto, personalizado_atual) = self.ponte.teto_limitador();
            let ligado = objeto
                .get("limitador_cpu_ligado")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| self.ponte.limitador_ligado());
            let opcao = objeto
                .get("limitador_cpu_opcao")
                .and_then(|v| v.as_str())
                .unwrap_or(&opcao_atual)
                .to_string();
            let personalizado = objeto
                .get("limitador_cpu_personalizado_percent")
                .and_then(numero)
                .unwrap_or(personalizado_atual);
            let espera = objeto
                .get("limitador_cpu_gatilho_seg")
                .and_then(numero)
                .map(|n| n.round() as i64)
                .unwrap_or_else(|| self.ponte.espera_limitador());
            if ligado != self.ponte.limitador_ligado()
                || opcao != opcao_atual
                || (personalizado - personalizado_atual).abs() > f64::EPSILON
                || espera != self.ponte.espera_limitador()
            {
                self.ponte.definir_limitador(ligado, &opcao, personalizado, espera);
            }
        }

        // Fundo: afinidade + disco (grupo).
        if [
            "afinidade_ligada",
            "afinidade_nucleos_fundo",
            "prioridade_disco_ligada",
        ]
        .iter()
        .any(|chave| objeto.contains_key(*chave))
        {
            let afinidade = objeto
                .get("afinidade_ligada")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| self.ponte.afinidade_ligada());
            let nucleos = objeto
                .get("afinidade_nucleos_fundo")
                .and_then(numero)
                .map(|n| n.round() as i64)
                .unwrap_or_else(|| self.ponte.nucleos_fundo());
            let disco = objeto
                .get("prioridade_disco_ligada")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| self.ponte.disco_ligado());
            if afinidade != self.ponte.afinidade_ligada()
                || nucleos != self.ponte.nucleos_fundo()
                || disco != self.ponte.disco_ligado()
            {
                self.ponte.definir_fundo(afinidade, nucleos, disco);
            }
        }

        // Válvula de escape (grupo).
        if objeto.contains_key("valvula_escape_ligada")
            || objeto.contains_key("valvula_cpu_propria_percent")
        {
            let ligada = objeto
                .get("valvula_escape_ligada")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| self.ponte.valvula_ligada());
            let limite = objeto
                .get("valvula_cpu_propria_percent")
                .and_then(numero)
                .unwrap_or_else(|| self.ponte.valvula_limite_cpu());
            if ligada != self.ponte.valvula_ligada()
                || (limite - self.ponte.valvula_limite_cpu()).abs() > f64::EPSILON
            {
                self.ponte.definir_valvula(ligada, limite);
            }
        }

        // Vínculos inteiros: só reconstrói se mudou de verdade
        // (bind/unbind são o caminho normal).
        if let Some(vinculos) = objeto.get("vinculos_processo").and_then(|v| v.as_object()) {
            let novos: BTreeMap<String, String> = vinculos
                .iter()
                .filter_map(|(exe, perfil)| {
                    perfil
                        .as_str()
                        .map(|p| (exe_normalizado(exe), p.to_string()))
                })
                .collect();
            if novos != self.ponte.vinculos {
                let antigos: Vec<String> = self.ponte.vinculos.keys().cloned().collect();
                for exe in antigos {
                    if !novos.contains_key(&exe) {
                        self.ponte.remover_vinculo(&exe);
                    }
                }
                for (exe, perfil) in &novos {
                    if self.ponte.vinculos.get(exe) != Some(perfil) {
                        self.ponte.vincular(exe, perfil)?;
                    }
                }
            }
        }

        // valvula_registro é leitura: patch nela é ignorado.
        Ok(())
    }
}

// ---- leitura de argumentos -----------------------------------------

fn texto(args: &Value, chaves: &[&str]) -> Option<String> {
    chaves.iter().find_map(|chave| {
        args.get(*chave)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    })
}

fn nome_obrigatorio(args: &Value) -> Result<String, String> {
    texto(args, &["name", "profile", "perfil", "nome"])
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| "Dê um nome ao perfil.".to_string())
}

fn bool_arg(args: &Value, chaves: &[&str]) -> Option<bool> {
    chaves
        .iter()
        .find_map(|chave| args.get(*chave).and_then(|v| v.as_bool()))
}

/// Número JSON ou texto com vírgula decimal ("6,2" -> 6.2).
fn numero(valor: &Value) -> Option<f64> {
    match valor {
        Value::Number(n) => n.as_f64().filter(|n| n.is_finite()),
        Value::String(s) => s
            .trim()
            .trim_end_matches('%')
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite()),
        _ => None,
    }
}

fn exe_normalizado(texto: &str) -> String {
    let base = texto
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if base.is_empty() || base.ends_with(".exe") {
        base
    } else {
        format!("{base}.exe")
    }
}

fn niveis_arg(args: &Value) -> BTreeMap<String, String> {
    let fonte = args.get("levels").unwrap_or(args);
    fonte
        .as_object()
        .map(|objeto| {
            objeto
                .iter()
                .filter_map(|(exe, nivel)| {
                    nivel
                        .as_str()
                        .map(|n| (exe.to_lowercase(), n.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Marcados da exportação em qualquer formato razoável do front end:
/// `[{type, name}]`, `["foco:Nome"]` ou `{foco: [...], prioridade: [...]}`.
fn marcados_arg(args: &Value) -> Vec<(String, String)> {
    let mut marcados: Vec<(String, String)> = Vec::new();
    match args.get("marked") {
        Some(Value::Array(itens)) => {
            for item in itens {
                match item {
                    Value::Object(objeto) => {
                        let tipo = objeto
                            .get("type")
                            .or_else(|| objeto.get("tipo"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("foco");
                        if let Some(nome) = objeto
                            .get("name")
                            .or_else(|| objeto.get("nome"))
                            .and_then(|v| v.as_str())
                        {
                            marcados.push((tipo.to_string(), nome.to_string()));
                        }
                    }
                    Value::Array(par) => {
                        if let (Some(tipo), Some(nome)) = (
                            par.first().and_then(|v| v.as_str()),
                            par.get(1).and_then(|v| v.as_str()),
                        ) {
                            marcados.push((tipo.to_string(), nome.to_string()));
                        }
                    }
                    Value::String(texto) => {
                        if let Some((tipo, nome)) = texto.split_once(':') {
                            marcados.push((tipo.trim().to_string(), nome.trim().to_string()));
                        } else {
                            marcados.push(("foco".to_string(), texto.clone()));
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(Value::Object(objeto)) => {
            for tipo in ["foco", "prioridade"] {
                if let Some(Value::Array(nomes)) = objeto.get(tipo) {
                    for nome in nomes.iter().filter_map(|n| n.as_str()) {
                        marcados.push((tipo.to_string(), nome.to_string()));
                    }
                }
            }
        }
        _ => {}
    }
    marcados
}

/// Decisão da importação: `replace` como lista de booleanos na ordem
/// dos itens, lista de nomes para substituir, ou lista de
/// `{type, name, replace}`.
fn substituicoes_arg(args: &Value, exportacoes: &[Value]) -> Vec<bool> {
    let mut substituicoes = vec![false; exportacoes.len()];
    let Some(Value::Array(itens)) = args.get("replace") else {
        return substituicoes;
    };
    if itens.iter().all(|i| i.is_boolean()) {
        for (indice, item) in itens.iter().enumerate() {
            if let Some(destino) = substituicoes.get_mut(indice) {
                *destino = item.as_bool().unwrap_or(false);
            }
        }
        return substituicoes;
    }
    for item in itens {
        match item {
            Value::String(nome) => {
                for (indice, exportacao) in exportacoes.iter().enumerate() {
                    if exportacao.get("nome").and_then(|v| v.as_str()) == Some(nome.as_str()) {
                        substituicoes[indice] = true;
                    }
                }
            }
            Value::Object(objeto) => {
                let nome = objeto
                    .get("name")
                    .or_else(|| objeto.get("nome"))
                    .and_then(|v| v.as_str());
                let tipo = objeto
                    .get("type")
                    .or_else(|| objeto.get("tipo"))
                    .and_then(|v| v.as_str());
                let substituir = objeto
                    .get("replace")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                for (indice, exportacao) in exportacoes.iter().enumerate() {
                    let mesmo_nome =
                        exportacao.get("nome").and_then(|v| v.as_str()) == nome;
                    let mesmo_tipo = tipo.is_none()
                        || exportacao.get("tipo").and_then(|v| v.as_str()) == tipo;
                    if mesmo_nome && mesmo_tipo {
                        substituicoes[indice] = substituir;
                    }
                }
            }
            _ => {}
        }
    }
    substituicoes
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn numero_aceita_virgula_e_percentual() {
        assert_eq!(numero(&json!("6,2")), Some(6.2));
        assert_eq!(numero(&json!("10%")), Some(10.0));
        assert_eq!(numero(&json!(3.5)), Some(3.5));
        assert_eq!(numero(&json!("abc")), None);
    }

    #[test]
    fn marcados_nos_tres_formatos() {
        let args = json!({ "marked": [{ "type": "foco", "name": "Estudo" }] });
        assert_eq!(
            marcados_arg(&args),
            vec![("foco".to_string(), "Estudo".to_string())]
        );
        let args = json!({ "marked": ["prioridade:Jogo"] });
        assert_eq!(
            marcados_arg(&args),
            vec![("prioridade".to_string(), "Jogo".to_string())]
        );
        let args = json!({ "marked": { "foco": ["Estudo"], "prioridade": [] } });
        assert_eq!(
            marcados_arg(&args),
            vec![("foco".to_string(), "Estudo".to_string())]
        );
    }

    #[test]
    fn substituicoes_por_booleano_e_por_nome() {
        let exportacoes = vec![
            json!({ "tipo": "foco", "nome": "Estudo" }),
            json!({ "tipo": "prioridade", "nome": "Jogo" }),
        ];
        assert_eq!(
            substituicoes_arg(&json!({ "replace": [true, false] }), &exportacoes),
            vec![true, false]
        );
        assert_eq!(
            substituicoes_arg(&json!({ "replace": ["Jogo"] }), &exportacoes),
            vec![false, true]
        );
    }
}
