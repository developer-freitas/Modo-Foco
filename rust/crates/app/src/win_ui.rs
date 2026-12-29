//! Janela principal Win32 nativa do Modo Foco v2.
//!
//! Sete abas, páginas longas com rolagem própria (barra + roda do
//! mouse) em janela mínima 520x560, cartão do assistente/atalho dentro
//! da janela, ícone real do aplicativo na janela e na bandeja, e toda
//! ação ligada na ponte (nada de estado só em memória).
//!
//! A interface só desenha e pergunta; regra de produto mora na ponte
//! e no núcleo. Confirmação antes de fechar, atualização só com
//! permissão e aviso nunca roubando tela durante o foco.

pub(crate) use std::collections::{BTreeMap, BTreeSet, HashMap};
pub(crate) use std::path::PathBuf;
pub(crate) use std::sync::mpsc::Receiver;

pub(crate) use modo_foco_core::data::{EtapaAssistente, EXPLICACOES, PRIORITY_LEVELS};
pub(crate) use modo_foco_core::display::{mapa_exibicao, NOME_PERFIL_LIMITE_FOCO, NOME_PERFIL_LIMITE_PRIORIDADE, NOME_PERFIL_LIMITE_VINCULO};
pub(crate) use modo_foco_core::limiter::{formatar_percent, parse_percent, texto_compensacao_teto};
pub(crate) use modo_foco_core::validation::setinha_explicacao;
pub(crate) use modo_foco_core::version::{update_due, update_interval_minutes, update_silenced, version_parts, UPDATE_INTERVALS};
pub(crate) use modo_foco_core::wizard::{posicao_na_aba_assistente, proximo_item_assistente, pular_aba_assistente};
pub(crate) use modo_foco_win::{AtalhoGlobal, Bandeja, EventoBandeja};
pub(crate) use windows::core::{PCWSTR, PWSTR};
pub(crate) use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
pub(crate) use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, InvalidateRect, SetBkColor,
    SetBkMode, SetTextColor, UpdateWindow, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DEFAULT_QUALITY, FF_DONTCARE, FW_BOLD, FW_NORMAL, HBRUSH,
    HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
pub(crate) use windows::Win32::System::LibraryLoader::GetModuleHandleW;
pub(crate) use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
pub(crate) use windows::Win32::UI::Controls::{
    InitCommonControlsEx, SetScrollInfo, DRAWITEMSTRUCT, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
    NMHDR, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL,
};
pub(crate) use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
pub(crate) use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetClassNameW, GetClientRect, GetDlgCtrlID, GetMessageW,     GetWindowRect, GetWindowTextLengthW, GetWindowTextW, LoadCursorW,
    MessageBoxW, MoveWindow, PostQuitMessage,
    RegisterClassW, SendMessageW, SetTimer, SetWindowPos,
    SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage, WindowFromPoint,
    BS_AUTOCHECKBOX,
    BS_AUTORADIOBUTTON, BS_OWNERDRAW, CBN_SELCHANGE, CBS_DROPDOWNLIST, EN_CHANGE,
    ES_AUTOHSCROLL, ES_LEFT, ES_MULTILINE, ES_READONLY, ES_WANTRETURN, HMENU,
    HICON, IDC_ARROW, LBS_EXTENDEDSEL, LBS_NOTIFY, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MINMAXINFO, MSG, SC_MINIMIZE,
    SB_BOTTOM, SB_ENDSCROLL, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBTRACK,
    SB_VERT, SCROLLINFO, SIF_PAGE, SIF_POS, SIF_RANGE, SW_HIDE, SW_RESTORE,
    SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_GETMINMAXINFO, WM_KEYDOWN,
    WM_MOUSEWHEEL, WM_NOTIFY, WM_SETFONT, WM_SETICON, WM_SIZE, WM_SYSCOMMAND, WM_TIMER,
    WM_VSCROLL, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,     WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_THICKFRAME,
    WS_VISIBLE, WS_VSCROLL, ICON_BIG, ICON_SMALL,
};

pub(crate) use crate::atualizacao::{self, AtualizacaoDisponivel};
pub(crate) use crate::ponte::{linhas_status_cpu, EstadoPonte, Oferta};
pub(crate) use crate::textos::{ABAS, AJUDA, NOVIDADES, SITE, VERSAO};
pub(crate) use crate::validacao::{aceita_digitando, TipoCaixa};

// Paleta do protótipo visual aprovado (escuro, evolução do #0d1117
// do Python), em COLORREF (BGR). Só roupa: nenhuma regra muda.
const COR_FUNDO: u32 = 0x0017_110d; // #0d1117
const COR_SUPERFICIE: u32 = 0x0022_1b16; // #161b22
const COR_SUPERFICIE_ALT: u32 = 0x002c_221b; // #1b222c
const COR_SUPERFICIE_HOVER: u32 = 0x0036_2a22; // #222a36
const COR_BORDA: u32 = 0x0040_332a; // #2a3340
const COR_TEXTO: u32 = 0x00f3_ede6; // #e6edf3
const COR_TEXTO_APAGADO: u32 = 0x009e_948b; // #8b949e
const COR_AZUL: u32 = 0x00eb_6f1f; // #1f6feb
const COR_AZUL_HOVER: u32 = 0x00fd_8b38; // #388bfd
const COR_AZUL_PRESSIONADO: u32 = 0x00c8_5c1a; // #1a5cc8
const COR_VERMELHO: u32 = 0x0033_36da; // #da3633
const COR_VERMELHO_HOVER: u32 = 0x0049_51f8; // #f85149
const COR_VERMELHO_PRESSIONADO: u32 = 0x0024_23b6; // #b62324
const COR_PERIGO_FUNDO: u32 = 0x0019_1931; // #311919
const COR_PERIGO_TEXTO: u32 = 0x0092_94ff; // #ff9492
const COR_FOCO: u32 = 0x00ff_a658; // #58a6ff

const ID_ABAS: i32 = 100;
const ID_TOGGLE: i32 = 101;
const ID_PERFIL_FOCO: i32 = 102;
const ID_SALVAR_PERFIL: i32 = 103;
const ID_NOVO_PERFIL: i32 = 104;
const ID_EXCLUIR_PERFIL: i32 = 105;
const ID_EXPORTAR: i32 = 106;
const ID_IMPORTAR: i32 = 107;
const ID_VINCULO_TEXTO: i32 = 108;
const ID_VINCULO_PERFIL: i32 = 109;
const ID_VINCULAR: i32 = 110;
const ID_REMOVER_VINCULO: i32 = 111;
const ID_REGISTRO: i32 = 112;
const ID_PERFIL_PRIORIDADE: i32 = 120;
const ID_SALVAR_PRIORIDADE: i32 = 121;
const ID_NOVA_PRIORIDADE: i32 = 122;
const ID_EXCLUIR_PRIORIDADE: i32 = 123;
const ID_APLICAR_PRIORIDADE: i32 = 124;
const ID_LIMITADOR_LIGADO: i32 = 130;
const ID_OPCAO_MEIO: i32 = 131;
const ID_OPCAO_UM: i32 = 132;
const ID_OPCAO_DOIS: i32 = 133;
const ID_OPCAO_PERSONALIZADO: i32 = 134;
const ID_PERSONALIZADO_TEXTO: i32 = 135;
const ID_ESPERA_TEXTO: i32 = 136;
const ID_AFINIDADE: i32 = 137;
const ID_NUCLEOS_FUNDO: i32 = 138;
const ID_DISCO: i32 = 139;
const ID_LIMITADOS: i32 = 140;
const ID_VALVULA_LIGADA: i32 = 150;
const ID_VALVULA_LIMITE: i32 = 151;
const ID_VALVULA_SALVAR: i32 = 152;
const ID_VALVULA_REGISTRO: i32 = 153;
const ID_CFG_REABRIR: i32 = 160;
const ID_CFG_FECHAR_VINCULADO: i32 = 161;
const ID_CFG_JOGO_ABRIR: i32 = 162;
const ID_CFG_ATUALIZACAO_ABERTO: i32 = 163;
const ID_CFG_INTERVALO: i32 = 164;
const ID_CFG_RAM_VOLTAR: i32 = 165;
const ID_CFG_RAM_SALVAR: i32 = 166;
const ID_CFG_MINIMIZAR_OCULTOS: i32 = 167;
const ID_CFG_FECHAR_OCULTOS: i32 = 168;
const ID_CFG_ASSISTENTE: i32 = 169;
const ID_CFG_COPIAS: i32 = 170;
const ID_CFG_LIMPAR: i32 = 171;
const ID_CFG_DESINSTALAR: i32 = 172;
const ID_SITE: i32 = 180;
const ID_CARTAO_1: i32 = 190;
const ID_CARTAO_2: i32 = 191;
const ID_CARTAO_3: i32 = 192;
const ID_EXPLICACAO_BASE: i32 = 2000;
const ID_LINHA_BASE: i32 = 3000;
const ID_SETINHA_BASE: i32 = 4000;
const ID_NIVEL_BASE: i32 = 5000;
const ID_LIGACAO_BASE: i32 = 6000;

const TIMER_PRINCIPAL: usize = 1;
const SS_LEFT: u32 = 0;
const VK_ESCAPE: usize = 27;
const VK_PRIOR: usize = 33;
const VK_NEXT: usize = 34;


mod controles;
mod janela;
mod paginas;
mod acoes_comandos;
mod acoes_janela;
mod cartao;
mod arquivos_ofertas;
mod dialogos;
mod dialogos_fluxos;

pub(crate) use controles::*;
pub(crate) use janela::*;
pub(crate) use paginas::*;
pub(crate) use dialogos::*;
pub(crate) use dialogos_fluxos::*;

/// Cartão dentro da janela (assistente, atalho): um de cada vez,
/// aplicativo visível ao redor, nunca janela separada.
pub(crate) enum Cartao {
    Assistente {
        itens: Vec<&'static EtapaAssistente>,
        indice: usize,
    },
    Atalho,
}

pub(crate) struct Janela {
    hwnd: HWND,
    ponte: EstadoPonte,
    aba: usize,
    escala: f32,
    fonte_normal: HFONT,
    fonte_negrito: HFONT,
    fonte_titulo: HFONT,
    fonte_botao_grande: HFONT,
    pincel_fundo: HBRUSH,
    pincel_superficie: HBRUSH,
    controles_abas: HWND,
    /// Controles de cada aba com a posição base (sem rolagem).
    paginas: [Vec<(HWND, RECT)>; 7],
    rolagem: [i32; 7],
    altura_conteudo: [i32; 7],
    explicacoes_abertas: BTreeSet<String>,
    novidades_abertas: BTreeSet<String>,
    filhos_abertos: BTreeSet<String>,
    /// id dinâmico -> chave (explicação, novidade, linha, nível, ligação)
    mapa_ids: [HashMap<i32, String>; 7],
    linhas_foco: Vec<(String, HWND)>,
    assinatura_foco: String,
    linhas_prioridade: Vec<(String, HWND, HWND)>,
    assinatura_prioridade: String,
    prioridade_marcados: BTreeMap<String, String>,
    campos: HashMap<i32, String>,
    ultimos_validos: HashMap<i32, String>,
    cartao: Option<Cartao>,
    cartao_controles: Vec<HWND>,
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
    modal_aberto: bool,
    redimensionando: bool,
    ultimo_refresh: std::time::Instant,
}

/// Construtor de página: empilha controles de cima para baixo e
/// devolve a altura total do conteúdo (para a rolagem).
pub(crate) struct Construtor<'a> {
    janela: &'a mut Janela,
    aba: usize,
    x: i32,
    y: i32,
    largura: i32,
    controles: Vec<(HWND, RECT)>,
}
