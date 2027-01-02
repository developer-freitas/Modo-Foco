//! Front end Win32 nativo puro do Modo Foco v2 — remontagem fiel da
//! interface do Python v1.14.0.43 (`modo_foco.pyw`), com acabamento
//! premium discreto (paleta escura do original, grade 4/8, cantos
//! arredondados pequenos, estados completos e foco de teclado visível).
//!
//! Tudo é desenhado por este módulo em GDI com duplo buffer (abas,
//! botões, caixinhas, setinhas, combos, cartões, diálogos); só as caixas
//! de texto são controles EDIT nativos (Digitação, colar, acentos).
//! Zero WebView2, zero React, zero tao/wry. Nenhuma regra de produto
//! mora aqui: estado, fechamento, válvula, limitador, atualização e
//! arquivos vêm da ponte (`EstadoPonte`), do núcleo e da crate `win`.
//!
//! A janela só conhece a ponte; a fonte da verdade do desenho é o
//! Python, aba por aba, na mesma ordem, com os mesmos textos.

pub(crate) use std::collections::{BTreeMap, BTreeSet};
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::mpsc::Receiver;

pub(crate) use modo_foco_core::data::{EtapaAssistente, EXPLICACOES, PRIORITY_LEVELS, TITULOS_EXPLICACOES};
pub(crate) use modo_foco_core::display::{
    mapa_exibicao, nome_exibicao, NOME_PERFIL_LIMITE_FOCO, NOME_PERFIL_LIMITE_MENSAGEM,
    NOME_PERFIL_LIMITE_PRIORIDADE, NOME_PERFIL_LIMITE_VINCULO,
};
pub(crate) use modo_foco_core::limiter::{
    formatar_percent, parse_percent,
    texto_compensacao_teto,
};
pub(crate) use modo_foco_core::version::{
    update_due, update_interval_minutes, update_silenced, version_parts, UPDATE_INTERVALS,
};
pub(crate) use modo_foco_core::wizard::{
    posicao_na_aba_assistente, proximo_item_assistente, pular_aba_assistente,
};
pub(crate) use modo_foco_win::{AtalhoGlobal, Bandeja, EventoBandeja};
pub(crate) use windows::core::{PCWSTR, PWSTR};
pub(crate) use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
pub(crate) use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, HDC, HFONT};
pub(crate) use windows::Win32::System::LibraryLoader::GetModuleHandleW;
pub(crate) use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};
pub(crate) use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, LoadCursorW, PostQuitMessage, RegisterClassW, SendMessageW, SetTimer,
    SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, HICON, HMENU, IDC_ARROW, MSG,
    SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, WNDCLASSW, WS_CHILD,
    WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

pub(crate) use crate::atualizacao::{self, AtualizacaoDisponivel};
pub(crate) use crate::ponte::{linhas_status_cpu, EstadoPonte, Oferta};
pub(crate) use crate::textos::{ABAS, AJUDA, NOVIDADES, SITE, VERSAO};
pub(crate) use crate::validacao::{aceita_digitando, TipoCaixa};

// ---- paleta (a mesma do Python, em COLORREF 0x00BBGGRR) -----------------
pub(crate) const COR_FUNDO: u32 = 0x0017_110d; // #0d1117
pub(crate) const COR_SUPERFICIE: u32 = 0x0022_1b16; // #161b22
pub(crate) const COR_SUPERFICIE_2: u32 = 0x002c_2620; // #20262c (hover de superfície)
pub(crate) const COR_BOTAO: u32 = 0x003d_2621; // #21262d
pub(crate) const COR_BOTAO_HOVER: u32 = 0x003d_3630; // #30363d
pub(crate) const COR_BOTAO_PRESSIONADO: u32 = 0x0048_403a; // #3a4048
pub(crate) const COR_BORDA: u32 = 0x003d_3630; // #30363d
pub(crate) const COR_BORDA_FORTE: u32 = 0x0066_5450; // #505466
pub(crate) const COR_TEXTO: u32 = 0x00f3_ede6; // #e6edf3
pub(crate) const COR_TEXTO_2: u32 = 0x00d9_d1c9; // #c9d1d9
pub(crate) const COR_TEXTO_APAGADO: u32 = 0x009e_948b; // #8b949e
pub(crate) const COR_AZUL: u32 = 0x00eb_6f1f; // #1f6feb
pub(crate) const COR_AZUL_HOVER: u32 = 0x00fd_8b38; // #388bfd
pub(crate) const COR_AZUL_PRESSIONADO: u32 = 0x00c8_5c1a; // #1a5cc8
pub(crate) const COR_AZUL_CLARO: u32 = 0x00ff_a658; // #58a6ff
pub(crate) const COR_VERMELHO: u32 = 0x0033_36da; // #da3633
pub(crate) const COR_VERMELHO_HOVER: u32 = 0x0049_51f8; // #f85149
pub(crate) const COR_VERMELHO_PRESSIONADO: u32 = 0x0024_23b6; // #b62324
pub(crate) const COR_VERDE: u32 = 0x0050_b93f; // #3fb950
pub(crate) const COR_AMARELO: u32 = 0x0022_99d2; // #d29922
pub(crate) const COR_ERRO: u32 = 0x00ff_9492; // #ff9492 (GitHub danger fg)
pub(crate) const COR_BRANCO: u32 = 0x00ff_ffff; // #ffffff
pub(crate) const COR_SELECAO: u32 = 0x005e_3614; // #14365e (linha selecionada, azul)

// Mensagens sem constante na crate (valores do SDK).
pub(crate) const WM_ERASEBKGND: u32 = 0x0014;
pub(crate) const WM_SIZE: u32 = 0x0005;
pub(crate) const WM_PAINT: u32 = 0x000F;
pub(crate) const WM_CLOSE: u32 = 0x0010;
pub(crate) const WM_CREATE: u32 = 0x0001;
pub(crate) const WM_DESTROY: u32 = 0x0002;
pub(crate) const WM_MOUSEMOVE: u32 = 0x0200;
pub(crate) const WM_LBUTTONDOWN: u32 = 0x0201;
pub(crate) const WM_LBUTTONUP: u32 = 0x0202;
pub(crate) const WM_RBUTTONDOWN: u32 = 0x0204;
pub(crate) const WM_MOUSEWHEEL: u32 = 0x020A;
pub(crate) const WM_KEYDOWN: u32 = 0x0100;
pub(crate) const WM_CHAR: u32 = 0x0102;
pub(crate) const WM_TIMER: u32 = 0x0113;
pub(crate) const WM_COMMAND: u32 = 0x0111;
pub(crate) const WM_SETCURSOR: u32 = 0x0020;
pub(crate) const WM_GETMINMAXINFO: u32 = 0x0024;
pub(crate) const WM_SYSCOMMAND: u32 = 0x0112;
pub(crate) const WM_DPICHANGED: u32 = 0x02E0;
pub(crate) const WM_CAPTURECHANGED: u32 = 0x0215;
pub(crate) const WM_GETOBJECT: u32 = 0x003D;
pub(crate) const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub(crate) const WM_CTLCOLOREDIT: u32 = 0x0133;
pub(crate) const WM_KILLFOCUS: u32 = 0x0008;
pub(crate) const SC_MINIMIZE: usize = 0xF020;
pub(crate) const EN_CHANGE: usize = 0x0300;
pub(crate) const EN_SETFOCUS: usize = 0x0100;
pub(crate) const EN_KILLFOCUS: usize = 0x0200;
pub(crate) const EM_SETSEL: usize = 0x00B1;
pub(crate) const EM_REPLACESEL: usize = 0x00C2;
pub(crate) const WM_PASTE: u32 = 0x0302;
pub(crate) const VK_TAB: usize = 0x09;
pub(crate) const VK_RETURN: usize = 0x0D;
pub(crate) const VK_ESCAPE: usize = 0x1B;
pub(crate) const VK_SPACE: usize = 0x20;
pub(crate) const VK_UP: usize = 0x26;
pub(crate) const VK_DOWN: usize = 0x28;
pub(crate) const VK_LEFT: usize = 0x25;
pub(crate) const VK_RIGHT: usize = 0x27;
pub(crate) const VK_PRIOR: usize = 0x21;
pub(crate) const VK_NEXT: usize = 0x22;
pub(crate) const VK_END: usize = 0x23;
pub(crate) const VK_HOME: usize = 0x24;

pub(crate) const TIMER_PRINCIPAL: usize = 1;

mod acessivel;
mod acoes;
mod campo;
mod cartao;
mod combo;
mod desenhar;
mod desenho;
mod dialogos;
mod janela;
mod paginas;
mod controles;

pub(crate) use desenho::*;
pub(crate) use janela::{executar, janela, Cartao, Janela, UiEstado, WM_COMBO_ESCOLHEU};
pub(crate) use paginas::{Layout, OPCOES_LIMITADOR};
pub(crate) use controles::*;
pub(crate) use crate::exibicao::{linhas_registro_valvula, mb, nome_dado_amigavel, nome_vinculo_digitado, texto_teto_percent};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

/// Erro fatal sem console: caixinha simples em português.
pub(crate) fn avisar_erro(erro: &str) {
    unsafe {
        MessageBoxW(None, pcwstr(&largo(erro)), pcwstr(&largo("Abrir o Modo Foco")), MB_OK | MB_ICONERROR);
    }
}
pub(crate) static ICONE_BYTES: &[u8] = include_bytes!("../../resources/modo_foco.ico");

/// Registro de diagnóstico: uma linha por acontecimento importante da
/// janela, em `win32-diagnostico.log` na pasta de dados. Serve para saber,
/// num PC sem console, até onde o programa chegou e por que fechou.
pub(crate) fn diagnostico(marca: &str, detalhe: &str) {
    use std::fmt::Write as _;
    use std::io::Write as _;
    // Teto de 1 MiB com rotacao simples (.1): log nao cresce
    // para sempre. Trava serializa linhas de threads diferentes.
    const TETO_LOG: u64 = 1024 * 1024;
    static INICIO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static TRAVA: std::sync::Mutex<()> = std::sync::Mutex::new(());
    static TAMANHO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
    let inicio = *INICIO.get_or_init(std::time::Instant::now);
    let Some(pasta) = pasta_dados_diagnostico() else {
        return;
    };
    let _guarda = TRAVA.lock();
    let _ = std::fs::create_dir_all(&pasta);
    let caminho = pasta.join("win32-diagnostico.log");
    let mut tamanho = TAMANHO.load(std::sync::atomic::Ordering::Relaxed);
    if tamanho == u64::MAX {
        tamanho = std::fs::metadata(&caminho).map(|m| m.len()).unwrap_or(0);
    }
    if modo_foco_win::puro_ui::log_deve_rotacionar(tamanho, TETO_LOG) {
        let antigo = pasta.join("win32-diagnostico.log.1");
        let _ = std::fs::remove_file(&antigo);
        let _ = std::fs::rename(&caminho, &antigo);
        tamanho = 0;
    }
    let mut linha = format!("[{:8.3}s] {marca}", inicio.elapsed().as_secs_f32());
    if !detalhe.is_empty() {
        let detalhe: String = detalhe.chars().take(512).collect();
        let _ = write!(linha, ": {detalhe}");
    }
    linha.push('\n');
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&caminho) {
        if f.write_all(linha.as_bytes()).is_ok() {
            tamanho += linha.len() as u64;
        }
    }
    TAMANHO.store(tamanho, std::sync::atomic::Ordering::Relaxed);
}

/// Instala o registro de pânico: um defeito interno fica escrito no log
/// (sem console, a mensagem se perderia) e o programa fecha como antes.
#[cfg(windows)]
pub(crate) fn instalar_registro_de_panico() {
    let padrao = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let local = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        let mensagem = std::format_args!("[pânico] {} em {local}", info.payload().downcast_ref::<&str>().copied().or_else(|| info.payload().downcast_ref::<String>().map(|s| s.as_str())).unwrap_or("?")).to_string();
        diagnostico("PANICO", &mensagem);
        padrao(info);
    }));
}

#[cfg(windows)]
fn pasta_dados_diagnostico() -> Option<std::path::PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    modo_foco_core::storage::pasta_dados_usuario(Some(&appdata))
}

#[cfg(not(windows))]
fn pasta_dados_diagnostico() -> Option<std::path::PathBuf> {
    None
}

/// Caixa de texto editável nativa, validada na digitação.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum CampoId {
    VinculoNome,
    PesquisaProcessos,
    PesquisaPrioridade,
    CpuPersonalizado,
    CpuEspera,
    ValvulaLimite,
    IntervaloCustom,
    RamCustom,
}

impl CampoId {
    pub(crate) fn regra(self) -> TipoCaixa {
        match self {
            // Nome de aplicativo: texto livre sem quebra de linha.
            CampoId::VinculoNome => TipoCaixa::NomeAplicativo,
            // Pesquisa na lista de processos: texto livre, igual ao vínculo.
            CampoId::PesquisaProcessos | CampoId::PesquisaPrioridade => TipoCaixa::NomeAplicativo,
            // Porcentagem do processador, 0,1 a 100.
            CampoId::CpuPersonalizado => TipoCaixa::Percentual { min: 0.1, max: 100.0 },
            // Esperar antes de limitar: 0 a 30 segundos.
            CampoId::CpuEspera => TipoCaixa::Segundos { min: 0, max: 30 },
            // Peso do próprio Modo Foco: 1 a 50.
            CampoId::ValvulaLimite => TipoCaixa::Percentual { min: 1.0, max: 50.0 },
            // Minutos entre perguntas: 1 a 1440.
            CampoId::IntervaloCustom => TipoCaixa::Segundos { min: 1, max: 1440 },
            // MB para fechar de novo quem voltar: 1 a 65536.
            CampoId::RamCustom => TipoCaixa::Megabytes { min: 1 },
        }
    }
}

/// Identidade estável de cada coisa clicável/focável da janela. Sobrevive
/// ao redesenho da página (a lista muda, a identidade não).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Id {
    Nenhum,
    Aba(usize),
    PerfilFoco,
    #[allow(dead_code)] // redundância declarada: salvar é automático
    SalvarPerfil,
    NovoPerfil,
    DuplicarPerfil,
    ExcluirPerfil,
    VinculoNome,
    PesquisaProcessos,
    LimparPesquisa,
    OrdenarProcessos,
    PesquisaPrioridade,
    LimparPesquisaPrioridade,
    OrdenarPrioridade,
    // Aba Conexões
    ConexaoFoco,
    ConexaoCpu,
    ConexaoConfiguracao,
    ConexaoPrioridade,
    CriarConexao,
    /// Desfazer ligação: (tipo, perfil de foco, alvo).
    DesfazerConexao(String, String, String),
    RegistroAtivacaoConfig,
    // Aba Perfis
    PerfilLinha(String, String),
    GrupoCabecalho(String),
    GrupoSeta(String),
    ExportarSelecionados,
    ImportarPerfis,
    AgruparDesagrupar,
    BackupPerfis,
    NovoPerfilCpu,
    NovoPerfilConfiguracao,
    DetalhesVoltar,
    DetalheCpuLigada,
    DetalheConfigLigada,
    SugestaoVinculo(String),
    VinculoPerfil,
    Vincular,
    RemoverVinculo,
    ToggleFoco,
    FocoSeta(String),
    FocoCaixa(String),
    PrioridadePerfil,
    #[allow(dead_code)] // redundância declarada: salvar é automático
    SalvarPrioridade,
    NovaPrioridade,
    ExcluirPrioridade,
    AplicarPrioridade,
    PrioCaixa(String),
    PrioNivel(String),
    Ligacao(String),
    LimitadorLigado,
    LimitadorOpcao,
    CpuPersonalizado,
    CpuEspera,
    CpuEsperaMais,
    CpuEsperaMenos,
    AfinidadeLigado,
    NucleosFundo,
    DiscoLigado,
    ValvulaLigado,
    ValvulaLimite,
    CfgReabrir,
    CfgFecharVinculado,
    CfgAtualizacaoAberto,
    IntervaloOpcao,
    IntervaloCustom,
    RamOpcao,
    RamCustom,
    CfgJogoAbrir,
    CfgFecharOcultos,
    CfgMinimizarOcultos,
    CfgAssistente,
    CfgCopias,
    CfgLimpar,
    CfgDesinstalar,
    Site,
    CartaoContinuar,
    CartaoPularEtapa,
    CartaoPularTudo,
    CartaoSim,
    CartaoNao,
    CartaoNunca,
    /// Seta de explicação/assunto: chave codificada (ver `chave_explicacao`).
    Explicacao(u16),
}

/// Chave numérica de cada setinha de explicação (TITULOS_EXPLICACOES e
/// assuntos da aba Novidades). 0..=999: índice em TITULOS_EXPLICACOES;
/// 1000 + v: versão `v` da aba Novidades; 2000 + v * 16 + i: assunto.
pub(crate) const CHAVE_NOVIDADES_VERSAO: u16 = 1000;
pub(crate) const CHAVE_NOVIDADES_ASSUNTO: u16 = 2000;

/// Estilo de texto (fonte + cor) dos rótulos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EstiloTexto {
    /// Título da aba: 14 pt negrito, texto principal.
    Titulo,
    /// Rótulo de seção: 11 pt negrito.
    Secao,
    /// Corpo 10 pt, texto principal.
    Corpo,
    /// Corpo 10 pt, apagado (explicações).
    Nota,
    /// Título de explicação/assunto: 10 pt negrito, texto 2.
    TituloExplicacao,
    /// Versão na aba Novidades: 11 pt negrito.
    TituloVersao,
    /// Texto 11 pt da Ajuda.
    Ajuda,
    /// Cabeçalho de seção da Ajuda (linha em caixa alta): 11 pt negrito.
    AjudaTitulo,
    /// Link azul sublinhado, 10 pt.
    Link,
    /// Estado do ATIVAR: 12 pt negrito.
    Estado,
    /// Registro (Consolas 9).
    Registro,
    /// Lista do limitador/válvula (Consolas 10).
    Mono,
    /// Aviso amarelo da válvula, 10 pt.
    Aviso,
    /// Ajudante na lista do Foco, apagado.
    Filho,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EstiloBotao {
    /// Azul (#1f6feb): ação principal.
    Primario,
    /// Neutro (#21262d).
    Secundario,
    /// Vermelho: DESATIVAR e ações destrutivas.
    Perigo,
    /// Botão grande do ATIVAR/DESATIVAR FOCO (11 pt negrito).
    Grande(Grande),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Grande {
    Ativar,
    Desativar,
}

/// Identidade de uma região com rolagem (página ou caixa interna).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum RegiaoId {
    Pagina(usize),
    TopoFoco,
    ListaFoco,
    ListaPrioridade,
    Ajuda,
    Registro,
    Caixa(u16),
}

/// Região com rolagem: viewport em coordenadas da página (região 0) e
/// conteúdo medido. A região 0 é a própria página (viewport = área útil).
#[derive(Clone, Debug)]
pub(crate) struct Regiao {
    pub(crate) id: RegiaoId,
    pub(crate) viewport: RECT,
    pub(crate) altura: i32,
    /// Deslocamento atual (0..=altura - viewport).
    pub(crate) offset: i32,
    /// Fixa na tela (não acompanha a rolagem da página): topo e lista do Foco.
    pub(crate) fixa: bool,
}

/// Um elemento desenhável/clicável da página.
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) id: Id,
    pub(crate) regiao: usize,
    pub(crate) ret: RECT,
    pub(crate) especie: Especie,
}

#[derive(Clone, Debug)]
pub(crate) enum Especie {
    Texto {
        texto: String,
        estilo: EstiloTexto,
    },
    /// Setinha de explicação/ajudante + título ao lado.
    Seta {
        titulo: String,
        aberta: bool,
        estilo_titulo: EstiloTexto,
        /// Setinha de ajudante na lista (sem título, quadrada ao lado da caixinha).
        sem_titulo: bool,
    },
    Botao {
        texto: String,
        estilo: EstiloBotao,
        habilitado: bool,
    },
    /// Caixinha de marcação com rótulo (quebra linha conforme a largura).
    Caixa {
        texto: String,
        marcado: bool,
        travado: bool,
        /// Sem rótulo: só a caixinha (linha da lista do Foco tem a seta ao lado).
        so_caixa: bool,
    },
    /// Caixa de escolha fechada (combobox) com seta para baixo.
    Combo {
        texto: String,
        habilitado: bool,
    },
    /// Linha de perfil na aba Perfis: selecionada fica azul.
    PerfilLinha {
        texto: String,
        marcado: bool,
    },
    /// Rótulo + caixa de escolha embutida (ligações de prioridade).
    Ligacao {
        texto: String,
        marcado: bool,
    },
    BotaoSpin {
        para_cima: bool,
    },
    Link {
        texto: String,
    },
    /// Moldura de caixa de texto (registro, listas): fundo superfície + borda.
    Moldura,
}

pub(crate) fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn pcwstr(texto: &[u16]) -> PCWSTR {
    PCWSTR(texto.as_ptr())
}

pub(crate) fn largo_sem_zero(texto: &str) -> Vec<u16> {
    texto.encode_utf16().collect()
}

/// Escala de DPI aplicada a uma medida lógica (96 dpi = 1,0).
#[inline]
pub(crate) fn px(escala: f32, valor: i32) -> i32 {
    (valor as f32 * escala).round() as i32
}

/// RECT a partir de (x, y, largura, altura).
#[inline]
pub(crate) fn retangulo(x: i32, y: i32, largura: i32, altura: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + largura.max(0),
        bottom: y + altura.max(0),
    }
}

#[inline]
pub(crate) fn largura_ret(r: RECT) -> i32 {
    r.right - r.left
}

#[inline]
pub(crate) fn altura_ret(r: RECT) -> i32 {
    r.bottom - r.top
}

#[inline]
pub(crate) fn contem(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

#[inline]
pub(crate) fn deslocar(r: RECT, dx: i32, dy: i32) -> RECT {
    RECT {
        left: r.left + dx,
        top: r.top + dy,
        right: r.right + dx,
        bottom: r.bottom + dy,
    }
}

/// Janela: abertura e mínimo moram em `exibicao` (testável fora do
/// Windows); o mínimo nunca passa da abertura.
pub(crate) use crate::exibicao::{
    JANELA_ALTURA, JANELA_ALTURA_MINIMA, JANELA_LARGURA, JANELA_LARGURA_MINIMA,
};

/// Família de texto: "Segoe UI Variable Text" quando existe (Windows 11),
/// caindo para "Segoe UI". Conferida de verdade ao criar (GetTextFaceW).
pub(crate) const FAMILIA_TEXTO: &str = "Segoe UI Variable Text";
pub(crate) const FAMILIA_TITULO: &str = "Segoe UI Variable Display";
pub(crate) const FAMILIA_RESERVA: &str = "Segoe UI";
pub(crate) const FAMILIA_MONO: &str = "Consolas";
