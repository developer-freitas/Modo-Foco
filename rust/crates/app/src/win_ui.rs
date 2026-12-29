//! Janela principal Win32 nativa do Modo Foco v2 — especificação visual exata
//! extraída do protótipo React aprovado (paleta escura #0d1117, cartões #161b22,
//! abas escuras próprias com sublinhado azul #1f6feb, zero WebView2/tao/wry).
//!
//! Usa exclusivamente a crate oficial `windows = "0.61"` já presente no projeto,
//! conectada 1:1 ao motor real (`EstadoPonte`, `modo-foco-core`, `modo-foco-win`).
//! Nenhuma regra de produto mora aqui.

pub(crate) use std::collections::{BTreeMap, BTreeSet, HashMap};
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::mpsc::Receiver;

pub(crate) use modo_foco_core::data::{EtapaAssistente, EXPLICACOES, PRIORITY_LEVELS};
pub(crate) use modo_foco_core::display::{
    mapa_exibicao, NOME_PERFIL_LIMITE_FOCO, NOME_PERFIL_LIMITE_PRIORIDADE,
    NOME_PERFIL_LIMITE_VINCULO,
};
pub(crate) use modo_foco_core::limiter::{formatar_percent, parse_percent, texto_compensacao_teto};
pub(crate) use modo_foco_core::version::{
    update_due, update_interval_minutes, update_silenced, version_parts, UPDATE_INTERVALS,
};
pub(crate) use modo_foco_core::wizard::{
    posicao_na_aba_assistente, proximo_item_assistente, pular_aba_assistente,
};
pub(crate) use modo_foco_win::{AtalhoGlobal, Bandeja, EventoBandeja};
pub(crate) use windows::core::{PCWSTR, PWSTR};
pub(crate) use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
pub(crate) use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, Ellipse,
    EndPaint, FillRect, GetDC, GetDeviceCaps, GetStockObject, IntersectClipRect, InvalidateRect,
    LineTo, MoveToEx, ReleaseDC, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, UpdateWindow, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DEFAULT_QUALITY, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, FF_DONTCARE, FW_BOLD, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBRUSH,
    HFONT, LOGPIXELSX, NULL_BRUSH, NULL_PEN, OPAQUE, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID,
    TRANSPARENT,
};
pub(crate) use windows::Win32::System::LibraryLoader::GetModuleHandleW;
pub(crate) use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
pub(crate) use windows::Win32::UI::Controls::{
    InitCommonControlsEx, SetScrollInfo, DRAWITEMSTRUCT, ICC_STANDARD_CLASSES,
    INITCOMMONCONTROLSEX,
};
pub(crate) use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
pub(crate) use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    DrawIconEx, GetClassNameW, GetClientRect, GetDlgCtrlID, GetMessageW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, LoadCursorW, MessageBoxW, MoveWindow, PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, WindowFromPoint, BS_OWNERDRAW, CBN_SELCHANGE, CBS_DROPDOWNLIST,
    DI_NORMAL, EN_CHANGE, ES_AUTOHSCROLL, ES_LEFT, ES_MULTILINE, ES_READONLY, ES_WANTRETURN,
    HICON, HMENU, ICON_BIG, ICON_SMALL, IDC_ARROW, LBS_EXTENDEDSEL, LBS_NOTIFY, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MINMAXINFO, MSG, SB_BOTTOM,
    SB_ENDSCROLL, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBTRACK, SB_VERT,
    SCROLLINFO, SC_MINIMIZE, SIF_PAGE, SIF_POS, SIF_RANGE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_HIDE, SW_RESTORE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT,
    WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_MOUSEWHEEL, WM_PAINT, WM_SETFONT, WM_SETICON, WM_SIZE,
    WM_SYSCOMMAND, WM_TIMER, WM_VSCROLL, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_POPUP, WS_SYSMENU,
    WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

pub(crate) use crate::atualizacao::{self, AtualizacaoDisponivel};
pub(crate) use crate::ponte::{linhas_status_cpu, EstadoPonte, Oferta};
pub(crate) use crate::textos::{ABAS, AJUDA, NOVIDADES, SITE, VERSAO};
pub(crate) use crate::validacao::{aceita_digitando, TipoCaixa};

// Paleta exata do protótipo React aprovado (src/index.css .dark), em COLORREF (0x00BBGGRR).
pub(crate) const COR_FUNDO: u32 = 0x0017_110d; // #0d1117
pub(crate) const COR_SUPERFICIE: u32 = 0x0022_1b16; // #161b22
pub(crate) const COR_SUPERFICIE_ALT: u32 = 0x002c_221b; // #1b222c
pub(crate) const COR_SUPERFICIE_HOVER: u32 = 0x0036_2a22; // #222a36
pub(crate) const COR_BORDA: u32 = 0x0040_332a; // #2a3340
pub(crate) const COR_BORDA_FORTE: u32 = 0x0066_5448; // #485466
pub(crate) const COR_TEXTO: u32 = 0x00f3_ede6; // #e6edf3
pub(crate) const COR_TEXTO_SEC: u32 = 0x00d9_d1c9; // #c9d1d9
pub(crate) const COR_TEXTO_APAGADO: u32 = 0x009e_948b; // #8b949e
pub(crate) const COR_AZUL: u32 = 0x00eb_6f1f; // #1f6feb
pub(crate) const COR_AZUL_HOVER: u32 = 0x00fd_8b38; // #388bfd
pub(crate) const COR_AZUL_PRESSIONADO: u32 = 0x00c8_5c1a; // #1a5cc8
pub(crate) const COR_VERMELHO: u32 = 0x0033_36da; // #da3633
pub(crate) const COR_VERMELHO_HOVER: u32 = 0x0049_51f8; // #f85149
pub(crate) const COR_VERMELHO_PRESSIONADO: u32 = 0x0024_23b6; // #b62324
pub(crate) const COR_PERIGO_FUNDO: u32 = 0x0019_1931; // #311919
pub(crate) const COR_PERIGO_TEXTO: u32 = 0x0092_94ff; // #ff9492
pub(crate) const COR_AVISO_FUNDO: u32 = 0x0011_222a; // #2a2211
pub(crate) const COR_AVISO_TEXTO: u32 = 0x0041_b3e3; // #e3b341
pub(crate) const COR_FOCO: u32 = 0x00ff_a658; // #58a6ff
pub(crate) const COR_BRANCO: u32 = 0x00ff_ffff; // #ffffff

// IDs fixos de controles estáticos fora da rolagem.
pub(crate) const ID_CABECALHO_TITULO: i32 = -1;
pub(crate) const ID_CABECALHO_SUBTITULO: i32 = -2;
pub(crate) const ID_CARTAO_TITULO: i32 = -4;
pub(crate) const ID_CARTAO_TEXTO: i32 = -5;
pub(crate) const ID_ESTADO_CABECALHO: i32 = -6;
pub(crate) const ID_RAM_CABECALHO: i32 = -7;
pub(crate) const ID_AVISO_VALVULA: i32 = -8;
pub(crate) const ID_CARTAO_SAUDACAO: i32 = -9;
pub(crate) const ID_ROTULO_NORMAL: i32 = -10;
pub(crate) const ID_ROTULO_SEC: i32 = -11;
pub(crate) const ID_ROTULO_APAGADO: i32 = -12;
pub(crate) const ID_ROTULO_TITULO_SECAO: i32 = -13;
pub(crate) const ID_ROTULO_FUNDO: i32 = -14;
pub(crate) const ID_ROTULO_AJUDA: i32 = -15;
pub(crate) const ID_ROTULO_INTERNO: i32 = -16;
pub(crate) const ID_ROTULO_AVISO_INTERNO: i32 = -17;

pub(crate) const ID_TOGGLE: i32 = 101;
pub(crate) const ID_PERFIL_FOCO: i32 = 102;
pub(crate) const ID_SALVAR_PERFIL: i32 = 103;
pub(crate) const ID_NOVO_PERFIL: i32 = 104;
pub(crate) const ID_EXCLUIR_PERFIL: i32 = 105;
pub(crate) const ID_EXPORTAR: i32 = 106;
pub(crate) const ID_IMPORTAR: i32 = 107;
pub(crate) const ID_VINCULO_TEXTO: i32 = 108;
pub(crate) const ID_VINCULO_PERFIL: i32 = 109;
pub(crate) const ID_VINCULAR: i32 = 110;
pub(crate) const ID_REMOVER_VINCULO: i32 = 111;
pub(crate) const ID_REGISTRO: i32 = 112;
pub(crate) const ID_PERFIL_PRIORIDADE: i32 = 120;
pub(crate) const ID_SALVAR_PRIORIDADE: i32 = 121;
pub(crate) const ID_NOVA_PRIORIDADE: i32 = 122;
pub(crate) const ID_EXCLUIR_PRIORIDADE: i32 = 123;
pub(crate) const ID_APLICAR_PRIORIDADE: i32 = 124;
pub(crate) const ID_LIMITADOR_LIGADO: i32 = 130;
pub(crate) const ID_OPCAO_MEIO: i32 = 131;
pub(crate) const ID_OPCAO_UM: i32 = 132;
pub(crate) const ID_OPCAO_DOIS: i32 = 133;
pub(crate) const ID_OPCAO_PERSONALIZADO: i32 = 134;
pub(crate) const ID_PERSONALIZADO_TEXTO: i32 = 135;
pub(crate) const ID_ESPERA_TEXTO: i32 = 136;
pub(crate) const ID_AFINIDADE: i32 = 137;
pub(crate) const ID_NUCLEOS_FUNDO: i32 = 138;
pub(crate) const ID_DISCO: i32 = 139;
pub(crate) const ID_LIMITADOS: i32 = 140;
pub(crate) const ID_VALVULA_LIGADA: i32 = 150;
pub(crate) const ID_VALVULA_LIMITE: i32 = 151;
pub(crate) const ID_VALVULA_SALVAR: i32 = 152;
pub(crate) const ID_VALVULA_REGISTRO: i32 = 153;
pub(crate) const ID_CFG_REABRIR: i32 = 160;
pub(crate) const ID_CFG_FECHAR_VINCULADO: i32 = 161;
pub(crate) const ID_CFG_JOGO_ABRIR: i32 = 162;
pub(crate) const ID_CFG_ATUALIZACAO_ABERTO: i32 = 163;
pub(crate) const ID_CFG_INTERVALO: i32 = 164;
pub(crate) const ID_CFG_RAM_VOLTAR: i32 = 165;
pub(crate) const ID_CFG_RAM_SALVAR: i32 = 166;
pub(crate) const ID_CFG_MINIMIZAR_OCULTOS: i32 = 167;
pub(crate) const ID_CFG_FECHAR_OCULTOS: i32 = 168;
pub(crate) const ID_CFG_ASSISTENTE: i32 = 169;
pub(crate) const ID_CFG_COPIAS: i32 = 170;
pub(crate) const ID_CFG_LIMPAR: i32 = 171;
pub(crate) const ID_CFG_DESINSTALAR: i32 = 172;
pub(crate) const ID_SITE: i32 = 180;
pub(crate) const ID_CARTAO_1: i32 = 190;
pub(crate) const ID_CARTAO_2: i32 = 191;
pub(crate) const ID_CARTAO_3: i32 = 192;

// 7 abas escuras owner-drawn (zero brilho branco do SysTabControl32).
pub(crate) const ID_ABA_BASE: i32 = 200;

// Faixas separadas e sem colisão para controles dinâmicos por aba.
pub(crate) const ID_EXPLICACAO_BASE: i32 = 2000;
pub(crate) const ID_LINHA_BASE: i32 = 3000;
pub(crate) const ID_SETINHA_BASE: i32 = 4000;
pub(crate) const ID_NIVEL_BASE: i32 = 5000;
pub(crate) const ID_LIGACAO_BASE: i32 = 6000;

pub(crate) const TIMER_PRINCIPAL: usize = 1;
pub(crate) const SS_LEFT: u32 = 0;
pub(crate) const WM_GETFONT: u32 = 0x0031;
pub(crate) const VK_ESCAPE: usize = 27;
pub(crate) const VK_RETURN: usize = 13;
pub(crate) const VK_PRIOR: usize = 33;
pub(crate) const VK_NEXT: usize = 34;
pub(crate) const VK_LEFT: usize = 37;
pub(crate) const VK_RIGHT: usize = 39;
pub(crate) const VK_HOME: usize = 36;
pub(crate) const VK_END: usize = 35;

mod acoes_comandos;
mod acoes_janela;
mod arquivos_ofertas;
mod cartao;
mod controles;
mod dialogos;
mod dialogos_fluxos;
mod janela;
mod paginas;

pub(crate) use controles::*;
pub(crate) use dialogos::*;
pub(crate) use dialogos_fluxos::*;
#[allow(unused_imports)]
pub(crate) use janela::*;

/// Tipo de caixa visual desenhada pelo WM_PAINT da janela principal,
/// em coordenadas base (roladas junto dos controles filhos).
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) enum TipoPainel {
    /// Cartão de seção (#161b22, borda #2a3340, canto 6px).
    Secao,
    /// Sub-caixa interna (#1b222c, borda #2a3340, canto 5px).
    Interno,
    /// Borda de caixa de lista sem preenchimento extra.
    MolduraLista,
    /// Linha divisória horizontal 1px (#2a3340).
    Divisor,
    /// Faixa de aviso (#2a2211, borda #2a3340, canto 5px).
    Aviso,
}

#[derive(Clone, Copy)]
pub(crate) struct PainelVisual {
    pub(crate) rect: RECT,
    pub(crate) tipo: TipoPainel,
}

/// Fundo real onde um controle owner-drawn está apoiado.
#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum FundoControle {
    Fundo,
    Superficie,
    SuperficieAlt,
}

/// Papel visual de um botão / controle owner-drawn.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) enum EstiloDesenho {
    Aba { ativa: bool },
    Heroi { ativo: bool },
    Primario,
    Secundario { fundo: FundoControle },
    PerigoSuave,
    Fantasma { fundo: FundoControle },
    Explicacao { aberta: bool, fundo: FundoControle, negrito: bool },
    SetinhaLinha { aberta: bool, fundo: FundoControle },
    Caixa { fundo: FundoControle },
    Radio { fundo: FundoControle },
}

/// Cartão dentro da janela (assistente ou atalho): um de cada vez,
/// encaixado acima da barra inferior mantendo as abas visíveis.
pub(crate) enum Cartao {
    Assistente {
        itens: Vec<&'static EtapaAssistente>,
        indice: usize,
    },
    Atalho,
}

/// Geometria do cartão para o WM_PAINT desenhar fundo arredondado e bolinhas.
#[derive(Clone, Copy)]
pub(crate) struct RetanguloCartao {
    pub(crate) rect: RECT,
    pub(crate) total_abas: usize,
    pub(crate) aba_atual: usize,
    pub(crate) mostrar_bolinhas: bool,
}

pub(crate) struct Janela {
    hwnd: HWND,
    ponte: EstadoPonte,
    aba: usize,
    escala: f32,
    icone: Option<HICON>,
    fonte_display: HFONT,
    fonte_titulo_secao: HFONT,
    fonte_subtitulo_secao: HFONT,
    fonte_normal: HFONT,
    fonte_medium: HFONT,
    fonte_negrito: HFONT,
    fonte_pequena: HFONT,
    fonte_pequena_negrito: HFONT,
    fonte_botao_grande: HFONT,
    fonte_mono: HFONT,
    pincel_fundo: HBRUSH,
    pincel_superficie: HBRUSH,
    pincel_superficie_alt: HBRUSH,
    pincel_aviso: HBRUSH,
    /// Cabeçalho fixo (igual ao React: ícone 32x32 + título + subtítulo + memória).
    cabecalho_titulo: HWND,
    cabecalho_subtitulo: HWND,
    cabecalho_ram: HWND,
    /// Barra de 7 abas escuras owner-drawn.
    botoes_abas: [HWND; 7],
    y_divisor_abas: i32,
    /// Barra inferior fixa (status + ATIVAR/DESATIVAR FOCO largura total).
    barra_estado: HWND,
    barra_toggle: HWND,
    y_divisor_barra: i32,
    /// Área visível das páginas entre as abas e a barra inferior.
    topo_pagina: i32,
    /// Controles filhos e painéis desenhados de cada aba (coordenadas sem rolagem).
    paginas: [Vec<(HWND, RECT)>; 7],
    paineis: [Vec<PainelVisual>; 7],
    /// Estado visual de marcação e estilo de cada controle owner-drawn (chave = id).
    estilos_botoes: HashMap<i32, EstiloDesenho>,
    marcados_ui: HashMap<i32, bool>,
    rolagem: [i32; 7],
    altura_conteudo: [i32; 7],
    explicacoes_abertas: BTreeSet<String>,
    novidades_abertas: BTreeSet<String>,
    filhos_abertos: BTreeSet<String>,
    mapa_ids: [HashMap<i32, String>; 7],
    linhas_foco: Vec<(String, HWND, i32)>,
    assinatura_foco: String,
    linhas_prioridade: Vec<(String, HWND, HWND, i32)>,
    assinatura_prioridade: String,
    prioridade_marcados: BTreeMap<String, String>,
    campos: HashMap<i32, String>,
    ultimos_validos: HashMap<i32, String>,
    cartao: Option<Cartao>,
    cartao_controles: Vec<HWND>,
    cartao_visual: Option<RetanguloCartao>,
    bandeja: Option<Bandeja>,
    _atalho: Option<AtalhoGlobal>,
    eventos_bandeja: Vec<Receiver<EventoBandeja>>,
    atualizacao_rx: Option<Receiver<Option<AtualizacaoDisponivel>>>,
    atualizacao_abertura: bool,
    ultima_conferencia: f64,
    pendentes_mostrados: bool,
    copias_perguntadas: bool,
    atalho_perguntado: bool,
    registro_mostrado: usize,
    limitados_mostrados: String,
    valvula_mostrada: usize,
    ram_mostrada: String,
    estado_mostrado: String,
    modal_aberto: bool,
    redimensionando: bool,
    ultimo_refresh: std::time::Instant,
}

/// Construtor de página: empilha cartões #161b22 e controles com medidas
/// exatas via GDI (`DT_CALCRECT | DT_WORDBREAK`), zero sobreposição.
pub(crate) struct Construtor<'a> {
    janela: &'a mut Janela,
    aba: usize,
    x: i32,
    y: i32,
    largura: i32,
    controles: Vec<(HWND, RECT)>,
    paineis: Vec<PainelVisual>,
    prox_explicacao: i32,
    prox_linha: i32,
    prox_seta: i32,
    prox_nivel: i32,
    prox_ligacao: i32,
    /// Início do cartão aberto no momento (para fechar em `fechar_secao`).
    inicio_secao: Option<(i32, i32, i32)>, // (x_externo, larg_externa, y_topo)
}
