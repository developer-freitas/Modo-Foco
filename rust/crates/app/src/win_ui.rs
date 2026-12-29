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

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use modo_foco_core::data::{EtapaAssistente, EXPLICACOES, PRIORITY_LEVELS};
use modo_foco_core::display::{mapa_exibicao, NOME_PERFIL_LIMITE_FOCO, NOME_PERFIL_LIMITE_PRIORIDADE, NOME_PERFIL_LIMITE_VINCULO};
use modo_foco_core::limiter::{formatar_percent, parse_percent, texto_compensacao_teto};
use modo_foco_core::validation::setinha_explicacao;
use modo_foco_core::version::{update_due, update_interval_minutes, update_silenced, version_parts, UPDATE_INTERVALS};
use modo_foco_core::wizard::{posicao_na_aba_assistente, proximo_item_assistente, pular_aba_assistente};
use modo_foco_win::{AtalhoGlobal, Bandeja, EventoBandeja};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, InvalidateRect, SetBkColor,
    SetBkMode, SetTextColor, UpdateWindow, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DEFAULT_QUALITY, FF_DONTCARE, FW_BOLD, FW_NORMAL, HBRUSH,
    HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, SetScrollInfo, DRAWITEMSTRUCT, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
    NMHDR, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetClassNameW, GetClientRect, GetDlgCtrlID, GetMessageW,     GetWindowRect, GetWindowTextLengthW, GetWindowTextW, LoadCursorW,
    MessageBoxW, MoveWindow, PostQuitMessage,
    RegisterClassW, SendMessageW, SetTimer, SetWindowPos,
    SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage, WindowFromPoint,
    BS_AUTOCHECKBOX,
    BS_AUTORADIOBUTTON, BS_OWNERDRAW, BS_PUSHBUTTON, CBN_SELCHANGE, CBS_DROPDOWNLIST, EN_CHANGE,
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

use crate::atualizacao::{self, AtualizacaoDisponivel};
use crate::ponte::{linhas_status_cpu, EstadoPonte, Oferta};
use crate::textos::{ABAS, AJUDA, NOVIDADES, SITE, VERSAO};
use crate::validacao::{aceita_digitando, TipoCaixa};

const COR_FUNDO: u32 = 0x0011_0d0d; // #0d1117 em COLORREF (BGR)
const COR_TEXTO: u32 = 0x00f3_ede6;
const COR_AZUL: u32 = 0x00eb_6f1f;
const COR_VERMELHO: u32 = 0x0049_383d;
const COR_PAINEL: u32 = 0x0022_1b16;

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

/// SendMessageW da crate 0.61 pede Option; aqui fica a forma curta.
fn enviar(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: quem chama garante controle vivo e parâmetros da mensagem.
    unsafe { SendMessageW(hwnd, msg, Some(wparam), Some(lparam)) }
}

static ICONE_BYTES: &[u8] = include_bytes!("../resources/modo_foco.ico");

fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

fn pcwstr(texto: &[u16]) -> PCWSTR {
    PCWSTR(texto.as_ptr())
}

/// Ícone real do aplicativo embutido no executável (32x32 do .ico).
fn icone_aplicativo() -> Option<HICON> {
    // Procura a entrada 32x32 do ICO e cria o HICON dela.
    if ICONE_BYTES.len() < 6 {
        return None;
    }
    let total = u16::from_le_bytes([ICONE_BYTES[4], ICONE_BYTES[5]]) as usize;
    let mut escolhida: Option<&[u8]> = None;
    for i in 0..total {
        let base = 6 + i * 16;
        if base + 16 > ICONE_BYTES.len() {
            break;
        }
        let largura = ICONE_BYTES[base];
        let tamanho = u32::from_le_bytes([
            ICONE_BYTES[base + 8],
            ICONE_BYTES[base + 9],
            ICONE_BYTES[base + 10],
            ICONE_BYTES[base + 11],
        ]) as usize;
        let deslocamento = u32::from_le_bytes([
            ICONE_BYTES[base + 12],
            ICONE_BYTES[base + 13],
            ICONE_BYTES[base + 14],
            ICONE_BYTES[base + 15],
        ]) as usize;
        if deslocamento + tamanho > ICONE_BYTES.len() {
            continue;
        }
        let dados = &ICONE_BYTES[deslocamento..deslocamento + tamanho];
        if largura == 32 {
            escolhida = Some(dados);
            break;
        }
        if escolhida.is_none() {
            escolhida = Some(dados);
        }
    }
    let dados = escolhida?;
    // Buffer alinhado em DWORD, como a documentação pede.
    let mut alinhado = vec![0u32; dados.len().div_ceil(4)];
    // SAFETY: copia os bytes da entrada para o buffer alinhado.
    unsafe {
        std::ptr::copy_nonoverlapping(
            dados.as_ptr(),
            alinhado.as_mut_ptr().cast::<u8>(),
            dados.len(),
        );
    }
    let bytes_alinhados =
        // SAFETY: fatia sobre o buffer alinhado vivo.
        unsafe { std::slice::from_raw_parts(alinhado.as_ptr().cast::<u8>(), dados.len()) };
    // SAFETY: entrada válida do .ico embutido, alinhada.
    let icone = unsafe {
        CreateIconFromResourceEx(
            bytes_alinhados,
            true,
            0x0003_0000,
            32,
            32,
            Default::default(),
        )
    };
    icone.ok()
}

fn fonte(tamanho: i32, negrito: bool) -> HFONT {
    let nome = largo("Segoe UI");
    // SAFETY: nome UTF-16 vivo durante a chamada; fonte nova do chamador.
    unsafe {
        CreateFontW(
            -tamanho,
            0,
            0,
            0,
            if negrito { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            pcwstr(&nome),
        )
    }
}

fn texto_controle(hwnd: HWND) -> String {
    // SAFETY: hwnd é controle vivo da janela.
    unsafe {
        let tamanho = GetWindowTextLengthW(hwnd);
        if tamanho <= 0 {
            return String::new();
        }
        let mut buffer = vec![0u16; tamanho as usize + 1];
        let lidos = GetWindowTextW(hwnd, &mut buffer);
        String::from_utf16_lossy(&buffer[..lidos.max(0) as usize])
    }
}

fn definir_texto(hwnd: HWND, texto: &str) {
    let texto_largo = largo(texto);
    // SAFETY: controle vivo; texto UTF-16 vivo durante a chamada.
    unsafe {
        let _ = SetWindowTextW(hwnd, pcwstr(&texto_largo));
    }
}

fn marcado(hwnd: HWND) -> bool {
    enviar(hwnd, 0x00F0, WPARAM(0), LPARAM(0)).0 != 0 // BM_GETCHECK
}

fn definir_marcado(hwnd: HWND, valor: bool) {
    enviar(
        hwnd,
        0x00F1, // BM_SETCHECK
        WPARAM(if valor { 1 } else { 0 }),
        LPARAM(0),
    );
}

fn selecao_combo(hwnd: HWND) -> i32 {
    enviar(hwnd, 0x0147, WPARAM(0), LPARAM(0)).0 as i32 // CB_GETCURSEL
}

fn definir_selecao_combo(hwnd: HWND, indice: i32) {
    enviar(hwnd, 0x014E, WPARAM(indice as usize), LPARAM(0)); // CB_SETCURSEL
}

fn lista_limpar(hwnd: HWND) {
    enviar(hwnd, 0x0184, WPARAM(0), LPARAM(0)); // LB_RESETCONTENT
}

fn lista_adicionar(hwnd: HWND, texto: &str) {
    let texto_largo = largo(texto);
    // SAFETY: controle vivo; texto vivo durante a chamada.
    enviar(
            hwnd,
            0x0180, // LB_ADDSTRING
            WPARAM(0),
            LPARAM(texto_largo.as_ptr() as isize),
        );
}

fn lista_preencher(hwnd: HWND, linhas: &[String]) {
    lista_limpar(hwnd);
    for linha in linhas {
        lista_adicionar(hwnd, linha);
    }
    // Rola para o fim (registro mais novo embaixo).
    let total = enviar(hwnd, 0x018B, WPARAM(0), LPARAM(0)).0; // LB_GETCOUNT
    if total > 0 {
        enviar(hwnd, 0x0197, WPARAM((total - 1) as usize), LPARAM(0)); // LB_SETTOPINDEX
    }
}

fn mensagem(dono: HWND, titulo: &str, texto: &str) {
    let titulo_largo = largo(titulo);
    let texto_largo = largo(texto);
    // SAFETY: janela dona viva; textos vivos durante a chamada modal.
    unsafe {
        MessageBoxW(
            Some(dono),
            pcwstr(&texto_largo),
            pcwstr(&titulo_largo),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn perguntar_sim_nao(dono: HWND, titulo: &str, texto: &str) -> bool {
    let titulo_largo = largo(titulo);
    let texto_largo = largo(texto);
    // SAFETY: janela dona viva; textos vivos durante a chamada modal.
    let resultado = unsafe {
        MessageBoxW(
            Some(dono),
            pcwstr(&texto_largo),
            pcwstr(&titulo_largo),
            MB_YESNO | MB_ICONQUESTION,
        )
    };
    resultado.0 == 6 // IDYES
}

pub fn avisar_erro(erro: &str) {
    let titulo = largo("Modo Foco");
    let texto = largo(erro);
    // SAFETY: sem janela dona; textos vivos durante a chamada.
    unsafe {
        MessageBoxW(
            None,
            pcwstr(&texto),
            pcwstr(&titulo),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Cartão dentro da janela (assistente, atalho): um de cada vez,
/// aplicativo visível ao redor, nunca janela separada.
enum Cartao {
    Assistente {
        itens: Vec<&'static EtapaAssistente>,
        indice: usize,
    },
    Atalho,
}

struct Janela {
    hwnd: HWND,
    ponte: EstadoPonte,
    aba: usize,
    escala: f32,
    fonte_normal: HFONT,
    fonte_negrito: HFONT,
    fonte_titulo: HFONT,
    fonte_botao_grande: HFONT,
    pincel_fundo: HBRUSH,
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

impl Janela {
    fn px(&self, valor: i32) -> i32 {
        (valor as f32 * self.escala).round() as i32
    }

    fn largura_cliente(&self) -> i32 {
        let mut rect = RECT::default();
        // SAFETY: janela viva.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rect);
        }
        (rect.right - rect.left).max(self.px(520))
    }

    fn altura_cliente(&self) -> i32 {
        let mut rect = RECT::default();
        // SAFETY: janela viva.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rect);
        }
        (rect.bottom - rect.top).max(self.px(560))
    }

    /// Altura visível da página (abaixo das abas).
    fn altura_pagina(&self) -> i32 {
        self.altura_cliente() - self.px(96)
    }

    fn controle(&self, id: i32) -> Option<HWND> {
        for pagina in &self.paginas {
            for (hwnd, _) in pagina {
                // SAFETY: controle vivo.
                if unsafe { GetDlgCtrlID(*hwnd) } == id {
                    return Some(*hwnd);
                }
            }
        }
        None
    }
}

/// Construtor de página: empilha controles de cima para baixo e
/// devolve a altura total do conteúdo (para a rolagem).
struct Construtor<'a> {
    janela: &'a mut Janela,
    aba: usize,
    x: i32,
    y: i32,
    largura: i32,
    controles: Vec<(HWND, RECT)>,
}

impl<'a> Construtor<'a> {
    fn px(&self, valor: i32) -> i32 {
        self.janela.px(valor)
    }

    fn criar(
        &mut self,
        classe: &str,
        texto: &str,
        estilo: u32,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        id: i32,
        fonte: HFONT,
    ) -> HWND {
        let classe_larga = largo(classe);
        let texto_largo = largo(texto);
        // SAFETY: janela pai viva; textos vivos durante a criação.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                pcwstr(&classe_larga),
                pcwstr(&texto_largo),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    estilo | WS_CHILD.0 | WS_VISIBLE.0,
                ),
                x,
                y,
                largura,
                altura,
                Some(self.janela.hwnd),
                Some(HMENU(id as isize as *mut std::ffi::c_void)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        if !hwnd.is_invalid() {
            // SAFETY: controle recém-criado.
            enviar(hwnd, WM_SETFONT, WPARAM(fonte.0 as usize), LPARAM(1));
            self.controles.push((
                hwnd,
                RECT {
                    left: x,
                    top: y,
                    right: x + largura,
                    bottom: y + altura,
                },
            ));
        }
        hwnd
    }

    fn espaco(&mut self, altura: i32) {
        self.y += self.px(altura);
    }

    fn titulo(&mut self, texto: &str) {
        let altura = self.px(34);
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            -1,
            self.janela.fonte_titulo,
        );
        self.y += altura;
    }

    fn rotulo(&mut self, texto: &str) {
        self.rotulo_altura(texto, altura_texto(texto, self.largura, self.janela.escala));
    }

    fn rotulo_altura(&mut self, texto: &str, altura: i32) {
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            -1,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(4);
    }

    fn rotulo_em(&mut self, texto: &str, x: i32, largura: i32) -> HWND {
        let altura = self.px(22);
        let hwnd = self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            x,
            self.y,
            largura,
            altura,
            -1,
            self.janela.fonte_normal,
        );
        hwnd
    }

    fn botao(&mut self, texto: &str, id: i32, largura: i32) -> HWND {
        let altura = self.px(30);
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.px(largura),
            altura,
            id,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(6);
        hwnd
    }

    fn botao_em(&mut self, texto: &str, id: i32, x: i32, largura: i32) -> HWND {
        let altura = self.px(30);
        self.criar(
            "BUTTON",
            texto,
            BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
            x,
            self.y,
            self.px(largura),
            altura,
            id,
            self.janela.fonte_normal,
        )
    }

    fn caixa(&mut self, texto: &str, id: i32, marcada: bool) -> HWND {
        let altura = self.px(24);
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            altura,
            id,
            self.janela.fonte_normal,
        );
        definir_marcado(hwnd, marcada);
        self.y += altura + self.px(2);
        hwnd
    }

    fn radio(&mut self, texto: &str, id: i32, marcada: bool, primeiro: bool) -> HWND {
        let altura = self.px(24);
        let grupo = if primeiro { 0x0002_0000 } else { 0 }; // WS_GROUP
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_AUTORADIOBUTTON as u32 | WS_TABSTOP.0 | grupo,
            self.x,
            self.y,
            self.largura,
            altura,
            id,
            self.janela.fonte_normal,
        );
        definir_marcado(hwnd, marcada);
        self.y += altura + self.px(2);
        hwnd
    }


    fn combo_em(
        &mut self,
        id: i32,
        itens: &[String],
        selecionado: usize,
        x: i32,
        largura: i32,
    ) -> HWND {
        let hwnd = self.criar(
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
            x,
            self.y,
            self.px(largura),
            self.px(220),
            id,
            self.janela.fonte_normal,
        );
        for item in itens {
            let item_largo = largo(item);
            // SAFETY: combo vivo; texto vivo durante a chamada.
            enviar(
                    hwnd,
                    0x0143,
                    WPARAM(0),
                    LPARAM(item_largo.as_ptr() as isize),
                );
        }
        if !itens.is_empty() {
            definir_selecao_combo(hwnd, selecionado.min(itens.len() - 1) as i32);
        }
        hwnd
    }


    fn edit_em(&mut self, id: i32, texto: &str, x: i32, largura: i32) -> HWND {
        let altura = self.px(28);
        self.criar(
            "EDIT",
            texto,
            ES_LEFT as u32 | ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
            x,
            self.y,
            self.px(largura),
            altura,
            id,
            self.janela.fonte_normal,
        )
    }

    fn lista(&mut self, id: i32, altura: i32) -> HWND {
        let altura_px = self.px(altura);
        let hwnd = self.criar(
            "LISTBOX",
            "",
            LBS_NOTIFY as u32 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            altura_px,
            id,
            self.janela.fonte_normal,
        );
        self.y += altura_px + self.px(6);
        hwnd
    }

    /// Explicação com setinha: fechada mostra só título; aberta desce
    /// o texto um pouco para dentro. Controle nunca some junto.
    fn explicacao(&mut self, chave: &str) {
        let titulo = crate::textos::titulo_explicacao(chave).unwrap_or(chave);
        let aberta = self.janela.explicacoes_abertas.contains(chave);
        let id = ID_EXPLICACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
        self.janela.mapa_ids[self.aba].insert(id, chave.to_string());
        let altura = self.px(24);
        self.criar(
            "BUTTON",
            &format!("{} {titulo}", setinha_explicacao(aberta)),
            BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura.min(self.px(420)),
            altura,
            id,
            self.janela.fonte_negrito,
        );
        self.y += altura + self.px(2);
        if aberta {
            if let Some((_, texto)) = EXPLICACOES.iter().find(|(c, _)| *c == chave) {
                let x_antigo = self.x;
                let largura_antiga = self.largura;
                self.x += self.px(18);
                self.largura -= self.px(18);
                self.rotulo(texto);
                self.x = x_antigo;
                self.largura = largura_antiga;
            }
        }
    }

    fn linha_botoes(&mut self, botoes: &[(&str, i32, i32)]) {
        let mut x = self.x;
        for (texto, id, largura) in botoes {
            self.botao_em(texto, *id, x, *largura);
            x += self.px(largura + 6);
        }
        self.y += self.px(36);
    }
}

/// Altura estimada de texto quebrado na largura dada.
fn altura_texto(texto: &str, largura_px: i32, escala: f32) -> i32 {
    let caracteres_por_linha = ((largura_px as f32 / escala) / 7.0).max(20.0) as usize;
    let mut linhas = 0usize;
    for paragrafo in texto.split('\n') {
        let tamanho = paragrafo.chars().count();
        linhas += (tamanho / caracteres_por_linha.max(1)).max(1)
            + if tamanho % caracteres_por_linha.max(1) > 0 {
                1
            } else {
                0
            };
    }
    ((linhas.max(1) as f32 * 19.0 + 4.0) * escala) as i32
}

static mut JANELA_PTR: *mut Janela = std::ptr::null_mut();

fn janela() -> Option<&'static mut Janela> {
    // SAFETY: só a thread da interface acessa, e nenhum chamador segura
    // a referência atravessando uma chamada modal.
    unsafe {
        if JANELA_PTR.is_null() {
            None
        } else {
            Some(&mut *JANELA_PTR)
        }
    }
}

pub fn executar() -> Result<(), String> {
    // SAFETY: inicializa controles comuns (abas) uma vez.
    unsafe {
        let controles = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES,
        };
        let _ = InitCommonControlsEx(&controles);
    }
    let ponte = EstadoPonte::carregar();
    // Ícone da bandeja: arquivo real do aplicativo na pasta de dados.
    let caminho_icone = ponte.pasta_dados.join("modo_foco.ico");
    if std::fs::read(&caminho_icone).map(|b| b != ICONE_BYTES).unwrap_or(true) {
        let _ = std::fs::write(&caminho_icone, ICONE_BYTES);
    }
    // SAFETY: módulo do próprio processo.
    let instancia = unsafe { GetModuleHandleW(None) }
        .map(|h| HINSTANCE(h.0))
        .unwrap_or_default();
    let classe_nome = largo("ModoFocoJanela");
    let icone = icone_aplicativo();
    // SAFETY: pincel de fundo escuro do produto.
    let pincel_fundo = unsafe { CreateSolidBrush(COLORREF(COR_FUNDO)) };
    let classe = WNDCLASSW {
        style: Default::default(),
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instancia,
        hIcon: icone.unwrap_or_default(),
        // SAFETY: cursor padrão do sistema.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: pincel_fundo,
        lpszMenuName: PCWSTR::null(),
        lpszClassName: pcwstr(&classe_nome),
    };
    // SAFETY: classe viva durante o registro.
    unsafe {
        RegisterClassW(&classe);
    }
    let titulo = largo("Modo Foco");
    // SAFETY: classe registrada acima; janela principal do produto.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe_nome),
            pcwstr(&titulo),
            WS_OVERLAPPED
                | WS_CAPTION
                | WS_SYSMENU
                | WS_THICKFRAME
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_VSCROLL
                | WS_CLIPCHILDREN,
            100,
            60,
            700,
            780,
            None,
            None,
            Some(instancia),
            None,
        )
    }
    .map_err(|_| "Não consegui abrir a janela do Modo Foco.".to_string())?;
    if let Some(icone) = icone {
        enviar(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(icone.0 as isize));
        enviar(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(icone.0 as isize));
    }
    let escala = 1.0f32;
    let foco_ativo = ponte.foco_ativo;
    let prioridade_marcados = ponte.niveis_prioridade();
    let mut janela_estado = Box::new(Janela {
        hwnd,
        ponte,
        aba: 0,
        escala,
        fonte_normal: fonte(15, false),
        fonte_negrito: fonte(15, true),
        fonte_titulo: fonte(21, true),
        fonte_botao_grande: fonte(20, true),
        pincel_fundo,
        controles_abas: HWND::default(),
        paginas: Default::default(),
        rolagem: [0; 7],
        altura_conteudo: [0; 7],
        explicacoes_abertas: BTreeSet::new(),
        novidades_abertas: BTreeSet::new(),
        filhos_abertos: BTreeSet::new(),
        mapa_ids: Default::default(),
        linhas_foco: Vec::new(),
        assinatura_foco: String::new(),
        linhas_prioridade: Vec::new(),
        assinatura_prioridade: String::new(),
        prioridade_marcados,
        campos: HashMap::new(),
        ultimos_validos: HashMap::new(),
        cartao: None,
        cartao_controles: Vec::new(),
        bandeja: None,
        _atalho: None,
        eventos_bandeja: Vec::new(),
        atualizacao_rx: None,
        atualizacao_abertura: false,
        ultima_conferencia: 0.0,
        pendentes_mostrados: false,
        copias_perguntadas: false,
        atalho_perguntado: false,
        registro_mostrado: 0,
        limitados_mostrados: String::new(),
        valvula_mostrada: 0,
        modal_aberto: false,
        redimensionando: false,
        ultimo_refresh: std::time::Instant::now(),
    });
    // Bandeja com ícone real + atalho global Ctrl+Alt+F.
    if let Some((bandeja, rx)) = Bandeja::criar(Some(&caminho_icone), foco_ativo) {
        janela_estado.bandeja = Some(bandeja);
        janela_estado.eventos_bandeja.push(rx);
    }
    if let Some((atalho, rx)) = AtalhoGlobal::criar() {
        janela_estado._atalho = Some(atalho);
        janela_estado.eventos_bandeja.push(rx);
    }
    // SAFETY: ponteiro global da thread da interface.
    unsafe {
        JANELA_PTR = &mut *janela_estado;
    }
    janela_estado.criar_cabecalho();
    janela_estado.criar_abas();
    janela_estado.reconstruir_todas();
    janela_estado.mostrar_aba(0);
    // SAFETY: janela viva.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        SetTimer(Some(hwnd), TIMER_PRINCIPAL, 500, None);
    }
    janela_estado.iniciar_cartao_inicial();
    janela_estado.conferir_atualizacao(true);
    // Laço de mensagens.
    let mut msg = MSG::default();
    loop {
        // SAFETY: msg local; janela principal viva até WM_QUIT.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        // SAFETY: mensagem recebida do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if janela_estado.ponte.saiu {
            break;
        }
    }
    // SAFETY: limpa o ponteiro global antes de derrubar o estado.
    unsafe {
        JANELA_PTR = std::ptr::null_mut();
    }
    Ok(())
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            // SAFETY: lparam aponta para MINMAXINFO vivo da chamada.
            unsafe {
                let info = &mut *(lparam.0 as *mut MINMAXINFO);
                info.ptMinTrackSize.x = 520;
                info.ptMinTrackSize.y = 560;
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if let Some(j) = janela() {
                j.posicionar_abas();
                j.redimensionando = true;
            }
            LRESULT(0)
        }
        WM_VSCROLL => {
            if let Some(j) = janela() {
                j.rolar_pagina(wparam);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(j) = janela() {
                let delta = ((wparam.0 >> 16) as i16) as i32;
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                if !controle_com_rolagem_propria(x, y) {
                    j.definir_rolagem(j.rolagem[j.aba] - delta / 2);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(j) = janela() {
                if wparam.0 == VK_ESCAPE && j.cartao.is_some() {
                    j.fechar_cartao();
                    return LRESULT(0);
                }
                if wparam.0 == VK_NEXT {
                    let pagina = j.altura_pagina();
                    j.definir_rolagem(j.rolagem[j.aba] + pagina);
                    return LRESULT(0);
                }
                if wparam.0 == VK_PRIOR {
                    let pagina = j.altura_pagina();
                    j.definir_rolagem(j.rolagem[j.aba] - pagina);
                    return LRESULT(0);
                }
            }
            // SAFETY: repassa ao padrão.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as i32;
            let codigo = ((wparam.0 >> 16) & 0xffff) as u32;
            if let Some(j) = janela() {
                j.comando(id, codigo);
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            // SAFETY: lparam aponta para NMHDR vivo da chamada.
            let cabecalho = unsafe { &*(lparam.0 as *const NMHDR) };
            if cabecalho.idFrom == ID_ABAS as usize {
                if let Some(j) = janela() {
                    let indice =
                        enviar(j.controles_abas, TCM_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                    if indice >= 0 {
                        j.mostrar_aba(indice as usize);
                    }
                }
            }
            LRESULT(0)
        }
        WM_DRAWITEM => {
            // SAFETY: lparam aponta para DRAWITEMSTRUCT vivo.
            let desenho = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            desenhar_botao(desenho);
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            // SAFETY: wparam é o HDC do controle sendo pintado.
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(hdc, COLORREF(COR_TEXTO));
                SetBkColor(hdc, COLORREF(COR_FUNDO));
                SetBkMode(hdc, TRANSPARENT);
            }
            if let Some(j) = janela() {
                return LRESULT(j.pincel_fundo.0 as isize);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if let Some(j) = janela() {
                j.timer();
            }
            LRESULT(0)
        }
        WM_SYSCOMMAND => {
            if (wparam.0 & 0xfff0) == SC_MINIMIZE as usize {
                if let Some(j) = janela() {
                    let (minimizar_ocultos, _) = j.ponte.comportamento_janela();
                    if minimizar_ocultos {
                        // SAFETY: janela viva.
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        return LRESULT(0);
                    }
                }
            }
            // SAFETY: repassa ao padrão.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_CLOSE => {
            if let Some(j) = janela() {
                let (_, fechar_ocultos) = j.ponte.comportamento_janela();
                if fechar_ocultos {
                    // SAFETY: janela viva; continua rodando na bandeja.
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    return LRESULT(0);
                }
                j.sair_de_verdade();
                return LRESULT(0);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: encerra o laço de mensagens.
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => {
            // SAFETY: repassa ao padrão.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

/// Roda do mouse sobre lista/edit/combo rola o controle, não a página.
fn controle_com_rolagem_propria(x: i32, y: i32) -> bool {
    // SAFETY: ponto da tela da mensagem da roda.
    let hwnd = unsafe {
        WindowFromPoint(windows::Win32::Foundation::POINT { x, y })
    };
    if hwnd.is_invalid() {
        return false;
    }
    let mut buffer = [0u16; 64];
    // SAFETY: hwnd vivo; buffer local.
    let tamanho = unsafe { GetClassNameW(hwnd, &mut buffer) };
    if tamanho <= 0 {
        return false;
    }
    let classe = String::from_utf16_lossy(&buffer[..tamanho as usize]);
    matches!(classe.as_str(), "ListBox" | "Edit" | "ComboBox")
}

impl Janela {
    fn criar_cabecalho(&mut self) {
        self.criar_solto(
            "STATIC",
            "Modo Foco",
            SS_LEFT,
            self.px(14),
            self.px(8),
            self.px(300),
            self.px(30),
            -1,
            self.fonte_titulo,
        );
        self.criar_solto(
            "STATIC",
            "Fecha o que distrai, segura o fundo e restaura tudo ao desativar.",
            SS_LEFT,
            self.px(14),
            self.px(36),
            self.px(560),
            self.px(20),
            -1,
            self.fonte_normal,
        );
    }

    fn criar_abas(&mut self) {
        let classe = largo("SysTabControl32");
        // SAFETY: janela pai viva.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                pcwstr(&classe),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0,
                ),
                0,
                0,
                100,
                40,
                Some(self.hwnd),
                Some(HMENU(ID_ABAS as isize as *mut std::ffi::c_void)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        self.controles_abas = hwnd;
        // SAFETY: controle vivo.
        enviar(hwnd, WM_SETFONT, WPARAM(self.fonte_normal.0 as usize), LPARAM(1));
        for (indice, nome) in ABAS.iter().enumerate() {
            let mut nome_largo = largo(nome);
            let item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: PWSTR(nome_largo.as_mut_ptr()),
                ..Default::default()
            };
            // SAFETY: controle vivo; item e texto vivos durante a chamada.
            enviar(
                    hwnd,
                    TCM_INSERTITEMW,
                    WPARAM(indice),
                    LPARAM(&item as *const TCITEMW as isize),
                );
        }
        self.posicionar_abas();
    }

    fn posicionar_abas(&self) {
        if self.controles_abas.is_invalid() {
            return;
        }
        // SAFETY: controle vivo.
        unsafe {
            let _ = MoveWindow(
                self.controles_abas,
                0,
                self.px(58),
                self.largura_cliente(),
                self.px(32),
                true,
            );
        }
    }

    fn mostrar_aba(&mut self, aba: usize) {
        if aba >= 7 {
            return;
        }
        self.aba = aba;
        // SAFETY: controle de abas vivo.
        enviar(self.controles_abas, TCM_SETCURSEL, WPARAM(aba), LPARAM(0));
        for (indice, pagina) in self.paginas.iter().enumerate() {
            for (hwnd, _) in pagina {
                // SAFETY: controle vivo.
                unsafe {
                    let _ = ShowWindow(*hwnd, if indice == aba { SW_SHOW } else { SW_HIDE });
                }
            }
        }
        self.aplicar_rolagem();
        self.atualizar_barra_rolagem();
        self.refresh_listas(true);
    }

    fn aplicar_rolagem(&self) {
        let rolagem = self.rolagem[self.aba];
        for (hwnd, base) in &self.paginas[self.aba] {
            // SAFETY: controle vivo.
            unsafe {
                let _ = MoveWindow(
                    *hwnd,
                    base.left,
                    base.top - rolagem,
                    base.right - base.left,
                    base.bottom - base.top,
                    true,
                );
            }
        }
        // SAFETY: janela viva; repinta o fundo onde a página saiu.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    fn atualizar_barra_rolagem(&self) {
        let pagina = self.altura_pagina().max(1);
        let conteudo = self.altura_conteudo[self.aba].max(pagina);
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: conteudo,
            nPage: pagina as u32,
            nPos: self.rolagem[self.aba],
            nTrackPos: 0,
        };
        // SAFETY: janela viva; info local viva durante a chamada.
        unsafe {
            SetScrollInfo(self.hwnd, SB_VERT, &info, true);
        }
    }

    fn definir_rolagem(&mut self, valor: i32) {
        let maximo = (self.altura_conteudo[self.aba] - self.altura_pagina()).max(0);
        self.rolagem[self.aba] = valor.clamp(0, maximo);
        self.aplicar_rolagem();
        self.atualizar_barra_rolagem();
    }

    fn rolar_pagina(&mut self, wparam: WPARAM) {
        let codigo = (wparam.0 & 0xffff) as u32;
        let atual = self.rolagem[self.aba];
        let pagina = self.altura_pagina();
        let novo = match codigo {
            x if x == SB_LINEUP.0 as u32 => atual - self.px(24),
            x if x == SB_LINEDOWN.0 as u32 => atual + self.px(24),
            x if x == SB_PAGEUP.0 as u32 => atual - pagina,
            x if x == SB_PAGEDOWN.0 as u32 => atual + pagina,
            x if x == SB_THUMBTRACK.0 as u32 => ((wparam.0 >> 16) & 0xffff) as i32,
            x if x == SB_BOTTOM.0 as u32 => i32::MAX / 2,
            x if x == SB_ENDSCROLL.0 as u32 => atual,
            _ => atual,
        };
        self.definir_rolagem(novo);
    }

    /// Guarda textos de edits antes de reconstruir (vínculo digitado
    /// não some ao trocar de aba ou redimensionar).
    fn guardar_campos(&mut self) {
        for pagina in &self.paginas {
            for (hwnd, _) in pagina {
                // SAFETY: controle vivo.
                let id = unsafe { GetDlgCtrlID(*hwnd) };
                if matches!(
                    id,
                    ID_VINCULO_TEXTO
                        | ID_PERSONALIZADO_TEXTO
                        | ID_ESPERA_TEXTO
                        | ID_VALVULA_LIMITE
                        | ID_CFG_RAM_VOLTAR
                ) {
                    self.campos.insert(id, texto_controle(*hwnd));
                }
            }
        }
    }

    fn reconstruir_todas(&mut self) {
        self.guardar_campos();
        for aba in 0..7 {
            self.reconstruir_pagina(aba);
        }
        self.mostrar_aba(self.aba);
    }

    fn reconstruir_pagina(&mut self, aba: usize) {
        self.guardar_campos();
        for (hwnd, _) in self.paginas[aba].drain(..) {
            // SAFETY: controle vivo da página sendo reconstruída.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        self.mapa_ids[aba].clear();
        let largura = self.largura_cliente() - self.px(28);
        let x_inicial = self.px(14);
        let y_inicial = self.px(98);
        let mut construtor = Construtor {
            janela: self,
            aba,
            x: x_inicial,
            y: y_inicial,
            largura,
            controles: Vec::new(),
        };
        match aba {
            0 => construtor.pagina_foco(),
            1 => construtor.pagina_prioridade(),
            2 => construtor.pagina_limitador(),
            3 => construtor.pagina_valvula(),
            4 => construtor.pagina_configuracoes(),
            5 => construtor.pagina_novidades(),
            _ => construtor.pagina_ajuda(),
        }
        let altura = construtor.y - y_inicial + (16.0 * construtor.janela.escala) as i32;
        let controles = std::mem::take(&mut construtor.controles);
        self.paginas[aba] = controles;
        self.altura_conteudo[aba] = altura;
        let maximo = (altura - self.altura_pagina()).max(0);
        self.rolagem[aba] = self.rolagem[aba].clamp(0, maximo);
        if aba == self.aba {
            self.aplicar_rolagem();
            self.atualizar_barra_rolagem();
        } else {
            for (hwnd, _) in &self.paginas[aba] {
                // SAFETY: controle vivo.
                unsafe {
                    let _ = ShowWindow(*hwnd, SW_HIDE);
                }
            }
        }
        self.refresh_listas(true);
    }
}

impl<'a> Construtor<'a> {
    fn pagina_foco(&mut self) {
        let nomes = self.janela.ponte.nomes_perfis();
        let perfil_atual = self.janela.ponte.perfil_atual.clone();
        let vinculos = self.janela.ponte.vinculos.clone();
        let foco_ativo = self.janela.ponte.foco_ativo;
        let perfil_em_uso = self.janela.ponte.perfil_em_uso.clone();
        let exibicao = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_FOCO);
        let exibidos: Vec<String> = exibicao.keys().cloned().collect();
        let selecionado = exibicao
            .iter()
            .position(|(_, completo)| completo == &perfil_atual)
            .unwrap_or(0);
        self.titulo("Foco");
        self.rotulo_em("Perfil:", self.x, self.px(60));
        self.combo_em(ID_PERFIL_FOCO, &exibidos, selecionado, self.x + self.px(62), 300);
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Salvar perfil", ID_SALVAR_PERFIL, 130),
            ("Novo perfil", ID_NOVO_PERFIL, 120),
            ("Excluir perfil", ID_EXCLUIR_PERFIL, 140),
        ]);
        self.linha_botoes(&[
            ("Exportar perfil", ID_EXPORTAR, 150),
            ("Importar perfil", ID_IMPORTAR, 150),
        ]);
        self.explicacao("foco_compartilhar");
        // Vínculo de processo.
        self.rotulo_em("Quando abrir:", self.x, self.px(110));
        let texto_vinculo = self
            .janela
            .campos
            .get(&ID_VINCULO_TEXTO)
            .cloned()
            .unwrap_or_default();
        self.edit_em(ID_VINCULO_TEXTO, &texto_vinculo, self.x + self.px(112), 170);
        self.y += self.px(34);
        self.rotulo_em("oferecer o perfil:", self.x, self.px(140));
        let exibicao_vinculo = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_VINCULO);
        let exibidos_vinculo: Vec<String> = exibicao_vinculo.keys().cloned().collect();
        let selecionado_vinculo = exibicao_vinculo
            .iter()
            .position(|(_, completo)| completo == &perfil_atual)
            .unwrap_or(0);
        self.combo_em(
            ID_VINCULO_PERFIL,
            &exibidos_vinculo,
            selecionado_vinculo,
            self.x + self.px(142),
            260,
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Vincular", ID_VINCULAR, 110),
            ("Remover vínculo", ID_REMOVER_VINCULO, 160),
        ]);
        if vinculos.is_empty() {
            self.rotulo("Nenhum aplicativo vinculado ainda.");
        } else {
            let linhas: Vec<String> = vinculos
                .iter()
                .map(|(exe, perfil)| format!("{exe}  →  {perfil}"))
                .collect();
            self.rotulo(&linhas.join("\n"));
        }
        self.explicacao("foco_vinculo_processo");
        self.explicacao("foco_pode_rodar");
        // Lista de aplicativos conhecidos rodando.
        let aplicativos = self.janela.ponte.listar_aplicativos();
        self.janela.assinatura_foco = aplicativos
            .iter()
            .map(|a| a.lower.clone())
            .collect::<Vec<_>>()
            .join("|");
        self.janela.linhas_foco.clear();
        if aplicativos.is_empty() {
            self.rotulo("Nenhum aplicativo conhecido rodando agora.");
        }
        for aplicativo in &aplicativos {
            let id = ID_LINHA_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, aplicativo.lower.clone());
            let texto = texto_linha_foco(aplicativo);
            let altura = self.px(24);
            let hwnd = self.criar(
                "BUTTON",
                &texto,
                BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
                self.x + self.px(28),
                self.y,
                self.largura - self.px(28),
                altura,
                id,
                self.janela.fonte_normal,
            );
            definir_marcado(hwnd, aplicativo.marcado || aplicativo.travado);
            // SAFETY: ajudante travado não desmarca sozinho.
            unsafe {
                let _ = EnableWindow(hwnd, !aplicativo.travado);
            }
            self.janela
                .linhas_foco
                .push((aplicativo.lower.clone(), hwnd));
            if !aplicativo.filhos.is_empty() {
                let id_seta = ID_SETINHA_BASE + self.janela.mapa_ids[self.aba].len() as i32;
                self.janela.mapa_ids[self.aba]
                    .insert(id_seta, aplicativo.lower.clone());
                let aberta = self.janela.filhos_abertos.contains(&aplicativo.lower);
                self.criar(
                    "BUTTON",
                    setinha_explicacao(aberta),
                    BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                    self.x,
                    self.y,
                    self.px(24),
                    altura,
                    id_seta,
                    self.janela.fonte_normal,
                );
            }
            self.y += altura + self.px(2);
            if self.janela.filhos_abertos.contains(&aplicativo.lower) {
                for filho in &aplicativo.filhos {
                    let x_antigo = self.x;
                    self.x += self.px(46);
                    self.rotulo(filho);
                    self.x = x_antigo;
                }
            }
        }
        self.espaco(6);
        let ram = self.janela.ponte
            .ram_status()
            .map(|r| {
                format!(
                    "Memória: {:.1} GB usados de {:.1} GB ({:.1} GB livres)",
                    r.usado_gb, r.total_gb, r.livre_gb
                )
            })
            .unwrap_or_else(|| "Memória: não consegui ler agora.".to_string());
        self.rotulo(&ram);
        // Botão grande ATIVAR/DESATIVAR.
        let altura_botao = self.px(52);
        let texto_botao = if foco_ativo {
            "DESATIVAR FOCO"
        } else {
            "ATIVAR FOCO"
        };
        self.criar(
            "BUTTON",
            texto_botao,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            altura_botao,
            ID_TOGGLE,
            self.janela.fonte_botao_grande,
        );
        self.y += altura_botao + self.px(8);
        let estado = if foco_ativo {
            format!("Foco ativo com o perfil \"{}\".", perfil_em_uso)
        } else {
            "Foco desativado.".to_string()
        };
        self.rotulo(&estado);
        self.lista(ID_REGISTRO, 150);
    }

    fn pagina_prioridade(&mut self) {
        let nomes = self.janela.ponte.nomes_prioridade();
        let ligadas = self.janela.ponte.ligacoes_prioridade();
        let nomes_foco = self.janela.ponte.nomes_perfis();
        let exibicao = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_PRIORIDADE);
        let exibidos: Vec<String> = exibicao.keys().cloned().collect();
        let selecionada = self.janela.ponte.prioridade_selecionada();
        let selecionado = exibicao
            .iter()
            .position(|(_, completo)| completo == &selecionada)
            .unwrap_or(0);
        self.titulo("Prioridade");
        self.rotulo_em("Perfil:", self.x, self.px(60));
        self.combo_em(
            ID_PERFIL_PRIORIDADE,
            &exibidos,
            selecionado,
            self.x + self.px(62),
            300,
        );
        self.y += self.px(34);
        self.linha_botoes(&[
            ("Salvar perfil", ID_SALVAR_PRIORIDADE, 130),
            ("Novo perfil", ID_NOVA_PRIORIDADE, 120),
            ("Excluir perfil", ID_EXCLUIR_PRIORIDADE, 140),
        ]);
        self.linha_botoes(&[
            ("Exportar perfil", ID_EXPORTAR, 150),
            ("Importar perfil", ID_IMPORTAR, 150),
        ]);
        self.explicacao("prioridade_compartilhar");
        self.explicacao("prioridade_aplicativos");
        let aplicativos = self.janela.ponte.listar_aplicativos();
        self.janela.assinatura_prioridade = aplicativos
            .iter()
            .map(|a| a.lower.clone())
            .collect::<Vec<_>>()
            .join("|");
        self.janela.linhas_prioridade.clear();
        if aplicativos.is_empty() {
            self.rotulo("Nenhum aplicativo conhecido rodando agora.");
        }
        let niveis: Vec<String> = PRIORITY_LEVELS.iter().map(|(n, _)| n.to_string()).collect();
        for aplicativo in &aplicativos {
            let id = ID_LINHA_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, aplicativo.lower.clone());
            let altura = self.px(28);
            let hwnd = self.criar(
                "BUTTON",
                &format!("{} — {:.0} MB", aplicativo.nome, aplicativo.memoria_mb),
                BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
                self.x,
                self.y,
                self.largura - self.px(210),
                altura,
                id,
                self.janela.fonte_normal,
            );
            let nivel_atual = self
                .janela
                .prioridade_marcados
                .get(&aplicativo.lower)
                .cloned();
            definir_marcado(hwnd, nivel_atual.is_some());
            let id_nivel = ID_NIVEL_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba]
                .insert(id_nivel, aplicativo.lower.clone());
            let indice_nivel = nivel_atual
                .as_ref()
                .and_then(|n| niveis.iter().position(|x| x == n))
                .unwrap_or(3); // Normal
            let combo = self.combo_em(
                id_nivel,
                &niveis,
                indice_nivel,
                self.x + self.largura - self.px(200),
                200,
            );
            self.janela
                .linhas_prioridade
                .push((aplicativo.lower.clone(), hwnd, combo));
            self.y += altura + self.px(4);
        }
        self.botao("Aplicar prioridade agora", ID_APLICAR_PRIORIDADE, 230);
        self.explicacao("prioridade_perfis_ligados");
        self.rotulo("Ligar este perfil de prioridade aos perfis de foco:");
        for nome in nomes_foco {
            let id = ID_LIGACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, nome.clone());
            self.caixa(&nome, id, ligadas.contains(&nome));
        }
    }

    fn pagina_limitador(&mut self) {
        let limitador_ligado = self.janela.ponte.limitador_ligado();
        let (opcao, teto, personalizado) = self.janela.ponte.teto_limitador();
        let nucleos_fisicos = self.janela.ponte.nucleos_fisicos();
        let espera = self.janela.ponte.espera_limitador();
        let afinidade = self.janela.ponte.afinidade_ligada();
        let opcoes_fundo = self.janela.ponte.opcoes_nucleos_fundo();
        let nucleos_fundo = self.janela.ponte.nucleos_fundo();
        let disco = self.janela.ponte.disco_ligado();
        self.titulo("Limitador de CPU");
        self.explicacao("cpu_como_trabalha");
        self.explicacao("cpu_desligado_padrao");
        self.caixa(
            "Ligar o limitador de CPU durante o foco",
            ID_LIMITADOR_LIGADO,
            limitador_ligado,
        );
        self.explicacao("cpu_limite_aplicativo");
        self.radio("Meio núcleo", ID_OPCAO_MEIO, opcao == "Meio núcleo", true);
        self.radio("Um núcleo", ID_OPCAO_UM, opcao == "Um núcleo", false);
        self.radio("Dois núcleos", ID_OPCAO_DOIS, opcao == "Dois núcleos", false);
        self.radio(
            "Personalizado (porcentagem do processador)",
            ID_OPCAO_PERSONALIZADO,
            opcao == "Personalizado",
            false,
        );
        let texto_personalizado = self
            .janela
            .campos
            .get(&ID_PERSONALIZADO_TEXTO)
            .cloned()
            .unwrap_or_else(|| formatar_percent(personalizado).trim_end_matches('%').to_string());
        self.rotulo_em("Porcentagem:", self.x, self.px(110));
        self.edit_em(
            ID_PERSONALIZADO_TEXTO,
            &texto_personalizado,
            self.x + self.px(112),
            90,
        );
        self.y += self.px(34);
        self.explicacao("cpu_quanto_nesta_maquina");
        self.rotulo(&format!(
            "Nesta máquina ({} núcleos físicos): o limite escolhido é {}.",
            nucleos_fisicos,
            formatar_percent(teto)
        ));
        self.explicacao("cpu_ajuste_media");
        self.rotulo(&texto_compensacao_teto(teto));
        self.explicacao("cpu_esperar");
        self.rotulo_em("Esperar antes de limitar (segundos):", self.x, self.px(280));
        let texto_espera = self
            .janela
            .campos
            .get(&ID_ESPERA_TEXTO)
            .cloned()
            .unwrap_or_else(|| espera.to_string());
        self.edit_em(ID_ESPERA_TEXTO, &texto_espera, self.x + self.px(282), 70);
        self.y += self.px(34);
        self.explicacao("cpu_afinidade");
        self.caixa(
            "Mandar o fundo para poucos núcleos",
            ID_AFINIDADE,
            afinidade,
        );
        self.rotulo_em("Núcleos para o fundo:", self.x, self.px(180));
        let opcoes: Vec<String> = opcoes_fundo
            .iter()
            .map(|n| n.to_string())
            .collect();
        let selecionado = opcoes
            .iter()
            .position(|n| n == &nucleos_fundo.to_string())
            .unwrap_or(0);
        self.combo_em(ID_NUCLEOS_FUNDO, &opcoes, selecionado, self.x + self.px(182), 90);
        self.y += self.px(34);
        self.explicacao("cpu_prioridade_disco");
        self.caixa(
            "Baixar a prioridade de disco do fundo",
            ID_DISCO,
            disco,
        );
        self.rotulo("Limitados nesta ativação do foco:");
        self.lista(ID_LIMITADOS, 180);
    }

    fn pagina_valvula(&mut self) {
        let valvula_ligada = self.janela.ponte.valvula_ligada();
        let valvula_limite = self.janela.ponte.valvula_limite_cpu();
        self.titulo("Válvula de escape");
        self.explicacao("valvula_como_trabalha");
        self.caixa(
            "Válvula de escape ligada (recomendado)",
            ID_VALVULA_LIGADA,
            valvula_ligada,
        );
        if !valvula_ligada {
            self.rotulo(
                "Desligada por você: nenhuma proteção da válvula age. \
                 O resto do Modo Foco continua igual.",
            );
        }
        self.explicacao("valvula_erro_interno");
        self.explicacao("valvula_renascendo");
        self.explicacao("valvula_windows_recusando");
        self.explicacao("valvula_cpu_propria");
        self.rotulo_em("Limite do próprio Modo Foco (%):", self.x, self.px(260));
        let texto_limite = self
            .janela
            .campos
            .get(&ID_VALVULA_LIMITE)
            .cloned()
            .unwrap_or_else(|| formatar_percent(valvula_limite).trim_end_matches('%').to_string());
        self.edit_em(ID_VALVULA_LIMITE, &texto_limite, self.x + self.px(262), 80);
        self.y += self.px(34);
        self.botao("Salvar válvula", ID_VALVULA_SALVAR, 150);
        self.explicacao("valvula_fechamento_fora");
        self.explicacao("valvula_registro");
        self.rotulo("Registro da válvula:");
        self.lista(ID_VALVULA_REGISTRO, 200);
    }

    fn pagina_configuracoes(&mut self) {
        let cfg_reabrir = self.janela.ponte.config_bool("reabrir_fechadas", true);
        let cfg_fechar = self
            .janela
            .ponte
            .config_bool("restaurar_ao_fechar_jogo", false);
        let cfg_jogo = self.janela.ponte.config_bool("ativar_ao_abrir_jogo", false);
        let cfg_atualizacao = self
            .janela
            .ponte
            .config_bool("perguntar_atualizacao_aberto", true);
        let cfg_intervalo = update_interval_minutes(&self.janela.ponte.config).to_string();
        let cfg_ram = self
            .janela
            .ponte
            .config
            .get("limitador_ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let (minimizar_ocultos, fechar_ocultos) = self.janela.ponte.comportamento_janela();
        self.titulo("Configurações");
        self.explicacao("config_reabrir");
        self.caixa(
            "Reabrir aplicações fechadas ao desativar",
            ID_CFG_REABRIR,
            cfg_reabrir,
        );
        self.explicacao("config_aplicativo_fechar");
        self.caixa(
            "Desativar o foco sozinho quando o aplicativo vinculado fechar",
            ID_CFG_FECHAR_VINCULADO,
            cfg_fechar,
        );
        self.explicacao("config_jogo_abrir");
        self.caixa(
            "Oferecer ativar quando um jogo conhecido abrir",
            ID_CFG_JOGO_ABRIR,
            cfg_jogo,
        );
        self.explicacao("config_atualizacao");
        self.caixa(
            "Perguntar de atualização também com o aplicativo aberto",
            ID_CFG_ATUALIZACAO_ABERTO,
            cfg_atualizacao,
        );
        self.rotulo_em("Perguntar a cada (minutos):", self.x, self.px(220));
        let intervalos: Vec<String> = UPDATE_INTERVALS.iter().map(|n| n.to_string()).collect();
        let atual = cfg_intervalo;
        let selecionado = intervalos.iter().position(|n| n == &atual).unwrap_or(3);
        self.combo_em(ID_CFG_INTERVALO, &intervalos, selecionado, self.x + self.px(222), 90);
        self.y += self.px(34);
        self.explicacao("config_memoria_voltar");
        self.rotulo_em("Fechar quem voltar com mais de (MB, 0 desliga):", self.x, self.px(340));
        let ram_atual = cfg_ram;
        let texto_ram = self
            .janela
            .campos
            .get(&ID_CFG_RAM_VOLTAR)
            .cloned()
            .unwrap_or_else(|| format!("{ram_atual:.0}"));
        self.edit_em(ID_CFG_RAM_VOLTAR, &texto_ram, self.x + self.px(342), 80);
        self.y += self.px(34);
        self.botao("Salvar memória de quem voltar", ID_CFG_RAM_SALVAR, 280);
        self.explicacao("config_icones_ocultos");
        self.caixa(
            "Minimizar para os ícones ocultos",
            ID_CFG_MINIMIZAR_OCULTOS,
            minimizar_ocultos,
        );
        self.caixa(
            "Fechar no X vai para os ícones ocultos (continua rodando)",
            ID_CFG_FECHAR_OCULTOS,
            fechar_ocultos,
        );
        self.explicacao("config_assistente");
        self.botao("Reabrir o assistente inicial", ID_CFG_ASSISTENTE, 280);
        self.explicacao("config_copias_antigas");
        self.botao("Limpar cópias antigas da pasta", ID_CFG_COPIAS, 300);
        self.explicacao("config_limpar_dados");
        self.botao("Limpar perfis e configurações", ID_CFG_LIMPAR, 300);
        self.explicacao("config_desinstalar");
        self.botao("Desinstalar o Modo Foco", ID_CFG_DESINSTALAR, 260);
        self.rotulo(&format!("Modo Foco v{VERSAO}"));
    }

    fn pagina_novidades(&mut self) {
        self.titulo("Novidades");
        self.rotulo(
            "O que mudou nas últimas versões. Clique na setinha da versão \
             para ver os assuntos, e na setinha do assunto para ler.",
        );
        for (versao, assuntos) in NOVIDADES.iter().take(3) {
            let chave_versao = format!("nov:{versao}");
            let aberta = self.janela.novidades_abertas.contains(&chave_versao);
            let id = ID_EXPLICACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
            self.janela.mapa_ids[self.aba].insert(id, chave_versao);
            let altura = self.px(28);
            self.criar(
                "BUTTON",
                &format!("{} {versao}", setinha_explicacao(aberta)),
                BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                self.x,
                self.y,
                self.largura.min(self.px(420)),
                altura,
                id,
                self.janela.fonte_negrito,
            );
            self.y += altura + self.px(2);
            if aberta {
                for (indice, (titulo, texto)) in assuntos.iter().enumerate() {
                    let chave = format!("nov:{versao}:{indice}");
                    let aberta_assunto = self.janela.novidades_abertas.contains(&chave);
                    let id_assunto = ID_EXPLICACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
                    self.janela.mapa_ids[self.aba].insert(id_assunto, chave);
                    let altura_assunto = self.px(24);
                    self.criar(
                        "BUTTON",
                        &format!("{} {titulo}", setinha_explicacao(aberta_assunto)),
                        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                        self.x + self.px(18),
                        self.y,
                        (self.largura - self.px(18)).min(self.px(460)),
                        altura_assunto,
                        id_assunto,
                        self.janela.fonte_normal,
                    );
                    self.y += altura_assunto + self.px(2);
                    if aberta_assunto {
                        let x_antigo = self.x;
                        let largura_antiga = self.largura;
                        self.x += self.px(36);
                        self.largura -= self.px(36);
                        self.rotulo(texto);
                        self.x = x_antigo;
                        self.largura = largura_antiga;
                    }
                }
            }
        }
        self.espaco(8);
        self.rotulo("Versões mais antigas e download direto ficam no site:");
        self.botao("Abrir o site do Modo Foco", ID_SITE, 260);
    }

    fn pagina_ajuda(&mut self) {
        self.titulo("Ajuda");
        let altura = self.px(1100);
        let hwnd = self.criar(
            "EDIT",
            &AJUDA.replace('\n', "\r\n"),
            ES_LEFT as u32 | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_WANTRETURN as u32 | WS_BORDER.0 | WS_VSCROLL.0,
            self.x,
            self.y,
            self.largura,
            altura,
            -1,
            self.janela.fonte_normal,
        );
        let _ = hwnd;
        self.y += altura + self.px(8);
    }
}

fn texto_linha_foco(aplicativo: &crate::ponte::LinhaAplicativo) -> String {
    if aplicativo.travado {
        format!(
            "{} — {:.0} MB (ajudante, vai junto)",
            aplicativo.nome, aplicativo.memoria_mb
        )
    } else {
        format!("{} — {:.0} MB", aplicativo.nome, aplicativo.memoria_mb)
    }
}

impl Janela {
    fn mapa_id(&self, id: i32) -> Option<String> {
        self.mapa_ids[self.aba]
            .get(&id)
            .cloned()
            .or_else(|| self.mapa_ids.iter().find_map(|m| m.get(&id).cloned()))
    }

    fn comando(&mut self, id: i32, codigo: u32) {
        // Explicações e novidades (setinhas).
        if id >= ID_EXPLICACAO_BASE && id < ID_LINHA_BASE {
            if let Some(chave) = self.mapa_id(id) {
                if chave.starts_with("nov:") {
                    if !self.novidades_abertas.remove(&chave) {
                        self.novidades_abertas.insert(chave);
                    }
                    self.reconstruir_pagina(5);
                } else {
                    if !self.explicacoes_abertas.remove(&chave) {
                        self.explicacoes_abertas.insert(chave);
                    }
                    self.reconstruir_pagina(self.aba);
                }
            }
            return;
        }
        // Setinha de ajudantes na lista do Foco.
        if id >= ID_SETINHA_BASE && id < ID_NIVEL_BASE {
            if let Some(lower) = self.mapa_id(id) {
                if !self.filhos_abertos.remove(&lower) {
                    self.filhos_abertos.insert(lower);
                }
                self.reconstruir_pagina(0);
            }
            return;
        }
        // Linhas de aplicativo (Foco marca, Prioridade marca nível).
        if id >= ID_LINHA_BASE && id < ID_SETINHA_BASE {
            if let Some(lower) = self.mapa_id(id) {
                if self.aba == 0 {
                    let marcado_agora = self
                        .linhas_foco
                        .iter()
                        .find(|(l, _)| *l == lower)
                        .map(|(_, hwnd)| marcado(*hwnd))
                        .unwrap_or(false);
                    self.ponte.alternar_marcacao(&lower, marcado_agora);
                    self.refresh_listas(true);
                } else if self.aba == 1 {
                    let (marcado_agora, nivel) = self
                        .linhas_prioridade
                        .iter()
                        .find(|(l, _, _)| *l == lower)
                        .map(|(_, hwnd, combo)| {
                            let indice = selecao_combo(*combo).max(0) as usize;
                            (
                                marcado(*hwnd),
                                PRIORITY_LEVELS
                                    .get(indice)
                                    .map(|(n, _)| n.to_string())
                                    .unwrap_or_else(|| "Normal".to_string()),
                            )
                        })
                        .unwrap_or((false, "Normal".to_string()));
                    if marcado_agora {
                        self.prioridade_marcados.insert(lower, nivel);
                    } else {
                        self.prioridade_marcados.remove(&lower);
                    }
                }
            }
            return;
        }
        // Nível de prioridade mudou na linha.
        if id >= ID_NIVEL_BASE && id < ID_LIGACAO_BASE && codigo == CBN_SELCHANGE {
            if let Some(lower) = self.mapa_id(id) {
                if self.prioridade_marcados.contains_key(&lower) {
                    let nivel = self
                        .linhas_prioridade
                        .iter()
                        .find(|(l, _, _)| *l == lower)
                        .map(|(_, _, combo)| {
                            let indice = selecao_combo(*combo).max(0) as usize;
                            PRIORITY_LEVELS
                                .get(indice)
                                .map(|(n, _)| n.to_string())
                                .unwrap_or_else(|| "Normal".to_string())
                        })
                        .unwrap_or_else(|| "Normal".to_string());
                    self.prioridade_marcados.insert(lower, nivel);
                }
            }
            return;
        }
        // Ligação prioridade <-> perfil de foco.
        if id >= ID_LIGACAO_BASE {
            if let Some(perfil) = self.mapa_id(id) {
                let ligado = self
                    .controle(id)
                    .map(marcado)
                    .unwrap_or(false);
                self.ponte.alternar_ligacao_prioridade(&perfil, ligado);
            }
            return;
        }
        match id {
            ID_TOGGLE => self.alternar_foco(true),
            ID_PERFIL_FOCO if codigo == CBN_SELCHANGE => {
                if let Some(nome) = self.nome_selecionado_combo(ID_PERFIL_FOCO, true) {
                    self.ponte.selecionar_perfil(&nome);
                    self.reconstruir_pagina(0);
                }
            }
            ID_SALVAR_PERFIL => {
                self.ponte.salvar_perfil_atual();
                self.refresh_listas(true);
            }
            ID_NOVO_PERFIL => {
                if let Some(nome) = dialogo_texto(self.hwnd, "Novo perfil", "Nome do perfil:") {
                    match self.ponte.novo_perfil(&nome) {
                        Ok(()) => self.reconstruir_pagina(0),
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_EXCLUIR_PERFIL => {
                let nome = self.ponte.perfil_atual.clone();
                if perguntar_sim_nao(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir o perfil \"{nome}\"?"),
                ) {
                    match self.ponte.excluir_perfil_atual() {
                        Ok(()) => self.reconstruir_pagina(0),
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_EXPORTAR => self.exportar(),
            ID_IMPORTAR => self.importar(),
            ID_VINCULAR => {
                let texto = self
                    .controle(ID_VINCULO_TEXTO)
                    .map(texto_controle)
                    .unwrap_or_default();
                let perfil = self
                    .nome_selecionado_combo(ID_VINCULO_PERFIL, true)
                    .unwrap_or_else(|| self.ponte.perfil_atual.clone());
                match self.ponte.vincular(&texto, &perfil) {
                    Ok(_) => {
                        self.campos.remove(&ID_VINCULO_TEXTO);
                        self.reconstruir_pagina(0);
                    }
                    Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                }
            }
            ID_REMOVER_VINCULO => {
                let texto = self
                    .controle(ID_VINCULO_TEXTO)
                    .map(texto_controle)
                    .unwrap_or_default();
                let base = texto
                    .trim()
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_lowercase();
                let exe = if base.ends_with(".exe") {
                    base
                } else {
                    format!("{base}.exe")
                };
                self.ponte.remover_vinculo(&exe);
                self.reconstruir_pagina(0);
            }
            ID_PERFIL_PRIORIDADE if codigo == CBN_SELCHANGE => {
                if let Some(nome) = self.nome_selecionado_combo(ID_PERFIL_PRIORIDADE, false) {
                    self.ponte.selecionar_prioridade(&nome);
                    self.prioridade_marcados = self.ponte.niveis_prioridade();
                    self.reconstruir_pagina(1);
                }
            }
            ID_SALVAR_PRIORIDADE => {
                let visiveis: BTreeSet<String> = self
                    .linhas_prioridade
                    .iter()
                    .map(|(lower, _, _)| lower.clone())
                    .collect();
                let marcados = self.prioridade_marcados.clone();
                self.ponte.salvar_prioridade(&marcados, &visiveis);
                self.refresh_listas(true);
            }
            ID_NOVA_PRIORIDADE => {
                if let Some(nome) =
                    dialogo_texto(self.hwnd, "Novo perfil de prioridade", "Nome do perfil:")
                {
                    match self.ponte.novo_perfil_prioridade(&nome) {
                        Ok(()) => {
                            self.prioridade_marcados = self.ponte.niveis_prioridade();
                            self.reconstruir_pagina(1);
                        }
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_EXCLUIR_PRIORIDADE => {
                let nome = self.ponte.prioridade_selecionada();
                if perguntar_sim_nao(
                    self.hwnd,
                    "Excluir perfil",
                    &format!("Excluir o perfil de prioridade \"{nome}\"?"),
                ) {
                    match self.ponte.excluir_prioridade_selecionada() {
                        Ok(()) => {
                            self.prioridade_marcados = self.ponte.niveis_prioridade();
                            self.reconstruir_pagina(1);
                        }
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_APLICAR_PRIORIDADE => {
                if self
                    .prioridade_marcados
                    .values()
                    .any(|nivel| nivel == "Tempo real")
                    && !perguntar_sim_nao(
                        self.hwnd,
                        "Prioridade",
                        "Tempo real pode travar o PC. Aplicar mesmo assim?",
                    )
                {
                    return;
                }
                let marcados = self.prioridade_marcados.clone();
                self.ponte.aplicar_prioridade_agora(&marcados);
                self.refresh_listas(true);
            }
            ID_LIMITADOR_LIGADO
            | ID_OPCAO_MEIO
            | ID_OPCAO_UM
            | ID_OPCAO_DOIS
            | ID_OPCAO_PERSONALIZADO => {
                self.salvar_limitador();
                self.reconstruir_pagina(2);
            }
            ID_PERSONALIZADO_TEXTO | ID_ESPERA_TEXTO if codigo == EN_CHANGE => {
                self.validar_campo(id);
            }
            ID_AFINIDADE | ID_DISCO => {
                self.salvar_fundo();
            }
            ID_NUCLEOS_FUNDO if codigo == CBN_SELCHANGE => {
                self.salvar_fundo();
            }
            ID_VALVULA_LIGADA => {
                let ligada = self.controle(ID_VALVULA_LIGADA).map(marcado).unwrap_or(true);
                let limite = self.ponte.valvula_limite_cpu();
                self.ponte.definir_valvula(ligada, limite);
                self.reconstruir_pagina(3);
            }
            ID_VALVULA_LIMITE if codigo == EN_CHANGE => {
                self.validar_campo(id);
            }
            ID_VALVULA_SALVAR => {
                let ligada = self.controle(ID_VALVULA_LIGADA).map(marcado).unwrap_or(true);
                let texto = self
                    .controle(ID_VALVULA_LIMITE)
                    .map(texto_controle)
                    .unwrap_or_default();
                let limite = parse_percent(&texto, self.ponte.valvula_limite_cpu())
                    .clamp(1.0, 50.0);
                self.ponte.definir_valvula(ligada, limite);
                self.campos.remove(&ID_VALVULA_LIMITE);
                self.reconstruir_pagina(3);
            }
            ID_CFG_REABRIR => {
                let valor = self.controle(id).map(marcado).unwrap_or(true);
                self.ponte.definir_config_bool("reabrir_fechadas", valor);
            }
            ID_CFG_FECHAR_VINCULADO => {
                let valor = self.controle(id).map(marcado).unwrap_or(false);
                self.ponte
                    .definir_config_bool("restaurar_ao_fechar_jogo", valor);
            }
            ID_CFG_JOGO_ABRIR => {
                let valor = self.controle(id).map(marcado).unwrap_or(false);
                self.ponte
                    .definir_config_bool("ativar_ao_abrir_jogo", valor);
            }
            ID_CFG_ATUALIZACAO_ABERTO => {
                let valor = self.controle(id).map(marcado).unwrap_or(true);
                self.ponte
                    .definir_config_bool("perguntar_atualizacao_aberto", valor);
            }
            ID_CFG_INTERVALO if codigo == CBN_SELCHANGE => {
                if let Some(hwnd) = self.controle(ID_CFG_INTERVALO) {
                    let indice = selecao_combo(hwnd).max(0) as usize;
                    if let Some(minutos) = UPDATE_INTERVALS.get(indice) {
                        self.ponte.definir_config_bool(
                            "perguntar_atualizacao_aberto",
                            self.ponte.config_bool("perguntar_atualizacao_aberto", true),
                        );
                        // Grava o intervalo direto na configuração.
                        self.ponte
                            .definir_intervalo_atualizacao(*minutos);
                    }
                }
            }
            ID_CFG_RAM_VOLTAR if codigo == EN_CHANGE => {
                self.validar_campo(id);
            }
            ID_CFG_RAM_SALVAR => {
                let texto = self
                    .controle(ID_CFG_RAM_VOLTAR)
                    .map(texto_controle)
                    .unwrap_or_default();
                let valor: f64 = texto.trim().parse().unwrap_or(0.0);
                self.ponte.definir_ram_voltar(valor.max(0.0));
                mensagem(
                    self.hwnd,
                    "Modo Foco",
                    if valor > 0.0 {
                        "Quem voltar acima desse tamanho fecha de novo durante o foco."
                    } else {
                        "Desligado: ninguém fecha de novo."
                    },
                );
            }
            ID_CFG_MINIMIZAR_OCULTOS => {
                let valor = self.controle(id).map(marcado).unwrap_or(false);
                self.ponte.definir_config_bool("minimizar_ocultos", valor);
            }
            ID_CFG_FECHAR_OCULTOS => {
                let valor = self.controle(id).map(marcado).unwrap_or(true);
                self.ponte.definir_config_bool("fechar_ocultos", valor);
            }
            ID_CFG_ASSISTENTE => {
                let itens = self.ponte.rever_assistente();
                self.abrir_cartao(Cartao::Assistente { itens, indice: 0 });
            }
            ID_CFG_COPIAS => {
                if self.ponte.copias_antigas_pendentes().is_empty()
                    && !self.ponte.excluir_copias_antigas()
                {
                    mensagem(
                        self.hwnd,
                        "Modo Foco",
                        "Não há cópias antigas para limpar na pasta do aplicativo.",
                    );
                } else if perguntar_sim_nao(
                    self.hwnd,
                    "Cópias antigas",
                    "Mandar as cópias antigas da pasta do aplicativo para a Lixeira?",
                ) {
                    if self.ponte.excluir_copias_antigas() {
                        mensagem(self.hwnd, "Modo Foco", "Cópias antigas limpas.");
                    }
                }
            }
            ID_CFG_LIMPAR => {
                if perguntar_sim_nao(
                    self.hwnd,
                    "Limpar perfis e configurações",
                    "Mandar perfis e configurações para a Lixeira e fechar \
                     para abrir limpo? O aplicativo continua instalado.",
                ) {
                    match self.ponte.limpar_dados() {
                        Ok(()) => self.fechar_janela(),
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_CFG_DESINSTALAR => {
                if perguntar_sim_nao(
                    self.hwnd,
                    "Desinstalar o Modo Foco",
                    "Remover o Modo Foco de verdade, com perfis, configurações \
                     e atalhos? Tudo vai para a Lixeira.",
                ) {
                    match self.ponte.desinstalar() {
                        Ok(()) => self.fechar_janela(),
                        Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                    }
                }
            }
            ID_SITE => {
                modo_foco_win::abrir_caminho(SITE, None);
            }
            ID_CARTAO_1 => self.cartao_botao(1),
            ID_CARTAO_2 => self.cartao_botao(2),
            ID_CARTAO_3 => self.cartao_botao(3),
            _ => {}
        }
    }

    fn nome_selecionado_combo(&self, id: i32, foco: bool) -> Option<String> {
        let hwnd = self.controle(id)?;
        let indice = selecao_combo(hwnd);
        if indice < 0 {
            return None;
        }
        let nomes = if foco {
            self.ponte.nomes_perfis()
        } else {
            self.ponte.nomes_prioridade()
        };
        let limite = if id == ID_VINCULO_PERFIL {
            NOME_PERFIL_LIMITE_VINCULO
        } else if foco {
            NOME_PERFIL_LIMITE_FOCO
        } else {
            NOME_PERFIL_LIMITE_PRIORIDADE
        };
        let exibicao = mapa_exibicao(&nomes, limite);
        exibicao
            .values()
            .nth(indice as usize)
            .cloned()
    }

    /// Validação na digitação: valor fora do padrão volta ao último
    /// válido, sem apagar o que a pessoa está digitando no meio.
    fn validar_campo(&mut self, id: i32) {
        let Some(hwnd) = self.controle(id) else {
            return;
        };
        let texto = texto_controle(hwnd);
        let tipo = match id {
            ID_PERSONALIZADO_TEXTO => TipoCaixa::Percentual {
                min: 0.1,
                max: 100.0,
            },
            ID_VALVULA_LIMITE => TipoCaixa::Percentual {
                min: 1.0,
                max: 50.0,
            },
            ID_ESPERA_TEXTO => TipoCaixa::Segundos { min: 0, max: 30 },
            ID_CFG_RAM_VOLTAR => TipoCaixa::Megabytes { min: 0 },
            _ => TipoCaixa::NomeAplicativo,
        };
        if aceita_digitando(tipo, &texto) {
            self.ultimos_validos.insert(id, texto.clone());
            self.campos.insert(id, texto);
            if id == ID_PERSONALIZADO_TEXTO || id == ID_ESPERA_TEXTO {
                self.salvar_limitador();
            }
        } else if let Some(valido) = self.ultimos_validos.get(&id).cloned() {
            definir_texto(hwnd, &valido);
        }
    }

    fn salvar_limitador(&mut self) {
        let ligado = self
            .controle(ID_LIMITADOR_LIGADO)
            .map(marcado)
            .unwrap_or(false);
        let opcao = if self.controle(ID_OPCAO_MEIO).map(marcado).unwrap_or(false) {
            "Meio núcleo"
        } else if self.controle(ID_OPCAO_DOIS).map(marcado).unwrap_or(false) {
            "Dois núcleos"
        } else if self
            .controle(ID_OPCAO_PERSONALIZADO)
            .map(marcado)
            .unwrap_or(false)
        {
            "Personalizado"
        } else {
            "Um núcleo"
        };
        let (_, _, personalizado_atual) = self.ponte.teto_limitador();
        let texto_personalizado = self
            .controle(ID_PERSONALIZADO_TEXTO)
            .map(texto_controle)
            .unwrap_or_default();
        let personalizado = parse_percent(&texto_personalizado, personalizado_atual);
        let texto_espera = self
            .controle(ID_ESPERA_TEXTO)
            .map(texto_controle)
            .unwrap_or_default();
        let espera: i64 = texto_espera
            .trim()
            .parse()
            .unwrap_or_else(|_| self.ponte.espera_limitador());
        self.ponte
            .definir_limitador(ligado, opcao, personalizado, espera);
    }

    fn salvar_fundo(&mut self) {
        let afinidade = self.controle(ID_AFINIDADE).map(marcado).unwrap_or(false);
        let disco = self.controle(ID_DISCO).map(marcado).unwrap_or(false);
        let nucleos = self
            .controle(ID_NUCLEOS_FUNDO)
            .map(|hwnd| {
                let indice = selecao_combo(hwnd).max(0) as usize;
                self.ponte
                    .opcoes_nucleos_fundo()
                    .get(indice)
                    .copied()
                    .unwrap_or(2)
            })
            .unwrap_or(2);
        self.ponte.definir_fundo(afinidade, nucleos, disco);
    }

    /// Alterna o foco com confirmação do que vai fechar (mesmo pelo
    /// atalho/bandeja, sem abrir a janela à força).
    fn alternar_foco(&mut self, confirmar: bool) {
        if self.ponte.foco_ativo {
            self.ponte.desativar_foco();
            self.depois_alternar();
            self.mostrar_pendentes();
            return;
        }
        match self.ponte.o_que_vai_fechar() {
            Ok(nomes) => {
                if confirmar && !nomes.is_empty() {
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
                        "\nAviso: páginas dentro de aplicativos (WebView2) fecham junto                          com o aplicativo principal, nunca sozinhas com ele aberto."
                    } else {
                        ""
                    };
                    if !perguntar_sim_nao(
                        self.hwnd,
                        "Ativar foco",
                        &format!(
                            "Fechar estes aplicativos?\n\n{lista}{extra}{aviso_webview}\n\n\
                             Quem tiver trabalho não salvo vai pedir para salvar antes."
                        ),
                    ) {
                        return;
                    }
                }
                match self.ponte.ativar_foco() {
                    Ok(()) => self.depois_alternar(),
                    Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                }
            }
            Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
        }
    }

    fn depois_alternar(&mut self) {
        if !self.ponte.foco_ativo && self.cartao.is_none() {
            self.iniciar_cartao_inicial();
        }
        if let Some(bandeja) = &self.bandeja {
            bandeja.definir_foco_ativo(self.ponte.foco_ativo);
        }
        self.reconstruir_pagina(0);
        self.refresh_listas(true);
    }

    fn mostrar_pendentes(&mut self) {
        if self.ponte.foco_ativo {
            return;
        }
        let pendentes = self.ponte.tomar_pendentes();
        if !pendentes.is_empty() {
            mensagem(
                self.hwnd,
                "Válvula de escape",
                &format!(
                    "Avisos que ficaram esperando:\n\n{}",
                    pendentes.join("\n\n")
                ),
            );
        }
    }

    fn fechar_janela(&mut self) {
        // SAFETY: janela viva.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    fn sair_de_verdade(&mut self) {
        if self.ponte.foco_ativo {
            if !perguntar_sim_nao(
                self.hwnd,
                "Modo Foco",
                "O foco está ativo. Desativar o foco, restaurando tudo, e sair?",
            ) {
                return;
            }
            self.ponte.desativar_foco();
        }
        self.ponte.encerrar();
        self.fechar_janela();
    }

    fn mostrar_janela(&mut self) {
        // SAFETY: janela viva.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// Timer de 500ms: eventos da trabalhadora, bandeja/atalho, sinal
    /// de segunda instância, listas, atualização periódica e ofertas.
    fn timer(&mut self) {
        if self.redimensionando {
            self.redimensionando = false;
            self.reconstruir_todas();
            self.posicionar_cartao();
        }
        let mudou = self.ponte.processar_eventos();
        if mudou {
            self.refresh_listas(false);
            if let Some(bandeja) = &self.bandeja {
                bandeja.definir_foco_ativo(self.ponte.foco_ativo);
            }
        }
        // Bandeja e atalho global.
        let mut eventos_bandeja: Vec<EventoBandeja> = Vec::new();
        for rx in &self.eventos_bandeja {
            while let Ok(evento) = rx.try_recv() {
                eventos_bandeja.push(evento);
            }
        }
        for evento in eventos_bandeja {
            match evento {
                EventoBandeja::Abrir => self.mostrar_janela(),
                EventoBandeja::Configuracoes => {
                    self.mostrar_janela();
                    self.mostrar_aba(4);
                }
                EventoBandeja::AlternarFoco => self.alternar_foco(true),
                EventoBandeja::Sair => self.sair_de_verdade(),
            }
        }
        // Segunda instância pediu para mostrar a janela.
        let sinal = self.ponte.pasta_dados.join("mostrar-janela.txt");
        if sinal.exists() {
            let _ = std::fs::remove_file(&sinal);
            self.mostrar_janela();
        }
        // Atualização conferida em thread (rede não trava a janela).
        if let Some(rx) = &self.atualizacao_rx {
            if let Ok(resultado) = rx.try_recv() {
                self.atualizacao_rx = None;
                if let Some(disponivel) = resultado {
                    self.receber_atualizacao(disponivel);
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
        // Listas vivas a cada 5 segundos.
        if self.ultimo_refresh.elapsed() >= std::time::Duration::from_secs(5) {
            self.ultimo_refresh = std::time::Instant::now();
            self.refresh_listas(false);
        }
        // Ofertas de vínculo/jogo: uma de cada vez, sem cartão/modal.
        if self.cartao.is_none() && !self.modal_aberto && !self.ponte.foco_ativo {
            if let Some(oferta) = self.ponte.proxima_oferta() {
                self.mostrar_janela();
                self.perguntar_oferta(oferta);
            }
        }
        if self.ponte.saiu {
            self.fechar_janela();
        }
    }

    fn refresh_listas(&mut self, forcar: bool) {
        // Registro da aba Foco.
        if forcar || self.registro_mostrado != self.ponte.registro.len() {
            if let Some(hwnd) = self.controle(ID_REGISTRO) {
                lista_preencher(hwnd, &self.ponte.registro);
                self.registro_mostrado = self.ponte.registro.len();
            }
        }
        // Limitados.
        let linhas = linhas_status_cpu(
            &self.ponte.limitados_status,
            &self.ponte.desistidos,
            self.ponte.foco_ativo,
            self.ponte.limitador_ligado(),
            &self.ponte.erro_limitador,
            &self.ponte.limitados_historico,
        );
        let assinatura = linhas.join("\n");
        if forcar || assinatura != self.limitados_mostrados {
            if let Some(hwnd) = self.controle(ID_LIMITADOS) {
                lista_preencher(hwnd, &linhas);
                self.limitados_mostrados = assinatura;
            }
        }
        // Registro da válvula.
        let registro_valvula = self.ponte.registro_valvula();
        if forcar || registro_valvula.len() != self.valvula_mostrada {
            if let Some(hwnd) = self.controle(ID_VALVULA_REGISTRO) {
                lista_preencher(hwnd, &registro_valvula);
                self.valvula_mostrada = registro_valvula.len();
            }
        }
        // Aplicativos: mesma lista só atualiza textos; lista nova
        // reconstrói a página preservando rolagem e setinhas.
        if self.aba == 0 {
            let aplicativos = self.ponte.listar_aplicativos();
            let assinatura = aplicativos
                .iter()
                .map(|a| a.lower.clone())
                .collect::<Vec<_>>()
                .join("|");
            if assinatura != self.assinatura_foco {
                self.reconstruir_pagina(0);
            } else {
                for aplicativo in &aplicativos {
                    if let Some((_, hwnd)) =
                        self.linhas_foco.iter().find(|(l, _)| *l == aplicativo.lower)
                    {
                        definir_texto(*hwnd, &texto_linha_foco(aplicativo));
                        definir_marcado(
                            *hwnd,
                            aplicativo.marcado || aplicativo.travado,
                        );
                    }
                }
            }
        }
        if self.aba == 1 {
            let aplicativos = self.ponte.listar_aplicativos();
            let assinatura = aplicativos
                .iter()
                .map(|a| a.lower.clone())
                .collect::<Vec<_>>()
                .join("|");
            if assinatura != self.assinatura_prioridade {
                self.reconstruir_pagina(1);
            }
        }
    }
}

impl Janela {
    // ---- cartão dentro da janela ---------------------------------

    fn iniciar_cartao_inicial(&mut self) {
        if self.ponte.foco_ativo {
            return; // assistente espera o foco desativar
        }
        let itens = self.ponte.itens_assistente();
        if !itens.is_empty() {
            self.abrir_cartao(Cartao::Assistente { itens, indice: 0 });
            return;
        }
        self.depois_cartao();
    }

    fn depois_cartao(&mut self) {
        if !self.atalho_perguntado
            && !self.ponte.nao_perguntar_atalho()
            && !self.ponte.atalho_existe()
        {
            self.atalho_perguntado = true;
            self.abrir_cartao(Cartao::Atalho);
            return;
        }
        if !self.copias_perguntadas && !self.ponte.foco_ativo {
            self.copias_perguntadas = true;
            let copias = self.ponte.copias_antigas_pendentes();
            if !copias.is_empty() {
                if perguntar_sim_nao(
                    self.hwnd,
                    "Cópias antigas",
                    "Ficaram cópias antigas dos seus dados na pasta do \
                     aplicativo. Seus perfis já estão guardados na pasta \
                     de dados. Mandar as cópias antigas para a Lixeira?",
                ) {
                    self.ponte.excluir_copias_antigas();
                } else {
                    self.ponte.manter_copias_antigas();
                }
            }
        }
        if !self.pendentes_mostrados {
            self.pendentes_mostrados = true;
            self.mostrar_pendentes();
        }
    }

    fn abrir_cartao(&mut self, cartao: Cartao) {
        self.fechar_controles_cartao();
        self.cartao = Some(cartao);
        self.desenhar_cartao();
    }

    fn fechar_controles_cartao(&mut self) {
        for hwnd in self.cartao_controles.drain(..) {
            // SAFETY: controle vivo do cartão.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }

    fn fechar_cartao(&mut self) {
        if let Some(Cartao::Assistente { itens, .. }) = &self.cartao {
            let itens = itens.clone();
            self.ponte.concluir_assistente(&itens);
        }
        self.cartao = None;
        self.fechar_controles_cartao();
        self.depois_cartao();
    }

    fn desenhar_cartao(&mut self) {
        self.fechar_controles_cartao();
        let (titulo, texto, botoes, aba_cartao): (String, String, Vec<&str>, Option<usize>) =
            match &self.cartao {
            Some(Cartao::Assistente { itens, indice }) => {
                let etapa = itens[*indice];
                let (posicao, total) = posicao_na_aba_assistente(itens, *indice);
                (
                    etapa.titulo.to_string(),
                    format!(
                        "{}\n\n{} — item {} de {} desta aba",
                        etapa.texto, etapa.aba, posicao, total
                    ),
                    vec!["Continuar", "Pular etapa", "Pular assistente"],
                    ABAS.iter().position(|a| *a == etapa.aba),
                )
            }
            Some(Cartao::Atalho) => (
                "Atalho na Área de Trabalho".to_string(),
                "Quer um atalho do Modo Foco na Área de Trabalho? \
                 Sem atalho nem fixado na barra, ele pergunta toda abertura."
                    .to_string(),
                vec!["Sim", "Não", "Não perguntar novamente"],
                None,
            ),
            None => return,
        };
        if let Some(aba) = aba_cartao {
            self.mostrar_aba(aba);
        }
        let largura = (self.largura_cliente() - self.px(80)).min(self.px(560));
        let x = (self.largura_cliente() - largura) / 2;
        let y = self.px(150);
        let altura_texto = altura_texto(&texto, largura - self.px(36), self.escala);
        let altura = self.px(64) + altura_texto + self.px(56);
        let painel = self.criar_solto(
            "STATIC",
            "",
            SS_LEFT | WS_BORDER.0,
            x,
            y,
            largura,
            altura,
            -1,
            self.fonte_normal,
        );
        self.cartao_controles.push(painel);
        let titulo_hwnd = self.criar_solto(
            "STATIC",
            &titulo,
            SS_LEFT,
            x + self.px(18),
            y + self.px(14),
            largura - self.px(36),
            self.px(30),
            -1,
            self.fonte_titulo,
        );
        self.cartao_controles.push(titulo_hwnd);
        let texto_hwnd = self.criar_solto(
            "STATIC",
            &texto,
            SS_LEFT,
            x + self.px(18),
            y + self.px(50),
            largura - self.px(36),
            altura_texto,
            -1,
            self.fonte_normal,
        );
        self.cartao_controles.push(texto_hwnd);
        let ids = [ID_CARTAO_1, ID_CARTAO_2, ID_CARTAO_3];
        let mut bx = x + self.px(18);
        for (indice, rotulo) in botoes.iter().enumerate() {
            let largura_botao = self.px(if rotulo.len() > 14 { 190 } else { 130 });
            let botao = self.criar_solto(
                "BUTTON",
                rotulo,
                BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                bx,
                y + altura - self.px(46),
                largura_botao,
                self.px(32),
                ids[indice],
                self.fonte_normal,
            );
            self.cartao_controles.push(botao);
            bx += largura_botao + self.px(8);
        }
        if let Some(primeiro) = self.cartao_controles.last() {
            // SAFETY: botão vivo do cartão.
            unsafe {
                let _ = SetFocus(Some(*primeiro));
            }
        }
    }

    fn posicionar_cartao(&mut self) {
        if self.cartao.is_some() {
            self.desenhar_cartao();
        }
    }

    fn criar_solto(
        &self,
        classe: &str,
        texto: &str,
        estilo: u32,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        id: i32,
        fonte: HFONT,
    ) -> HWND {
        let classe_larga = largo(classe);
        let texto_largo = largo(texto);
        // SAFETY: janela pai viva; textos vivos durante a criação.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                pcwstr(&classe_larga),
                pcwstr(&texto_largo),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    estilo | WS_CHILD.0 | WS_VISIBLE.0,
                ),
                x,
                y,
                largura,
                altura,
                Some(self.hwnd),
                Some(HMENU(id as isize as *mut std::ffi::c_void)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        if !hwnd.is_invalid() {
            // SAFETY: controle recém-criado; cartão fica por cima.
            unsafe {
                enviar(hwnd, WM_SETFONT, WPARAM(fonte.0 as usize), LPARAM(1));
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND(std::ptr::null_mut())),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        hwnd
    }

    fn cartao_botao(&mut self, botao: i32) {
        match &mut self.cartao {
            Some(Cartao::Assistente { itens, indice }) => {
                let proximo = match botao {
                    1 => proximo_item_assistente(itens.len(), *indice),
                    2 => pular_aba_assistente(itens, *indice),
                    _ => None,
                };
                match proximo {
                    Some(novo) => {
                        *indice = novo;
                        self.desenhar_cartao();
                    }
                    None => self.fechar_cartao(),
                }
            }
            Some(Cartao::Atalho) => {
                match botao {
                    1 => {
                        if self.ponte.criar_atalho() {
                            mensagem(
                                self.hwnd,
                                "Modo Foco",
                                "Atalho criado na Área de Trabalho.",
                            );
                        } else {
                            mensagem(
                                self.hwnd,
                                "Modo Foco",
                                "Não consegui criar o atalho agora.",
                            );
                        }
                    }
                    3 => self.ponte.definir_nao_perguntar_atalho(),
                    _ => {}
                }
                self.cartao = None;
                self.fechar_controles_cartao();
                self.depois_cartao();
            }
            None => {}
        }
    }

    // ---- exportar e importar -------------------------------------

    fn exportar(&mut self) {
        let disponiveis = self.ponte.exportacoes_disponiveis();
        if disponiveis.is_empty() {
            mensagem(self.hwnd, "Modo Foco", "Nenhum perfil para exportar.");
            return;
        }
        let rotulos: Vec<String> = disponiveis
            .iter()
            .map(|(tipo, nome, _)| {
                format!(
                    "{}: {}",
                    if tipo == "foco" { "Foco" } else { "Prioridade" },
                    nome
                )
            })
            .collect();
        let atual = format!("Foco: {}", self.ponte.perfil_atual);
        let Some((marcados, juntar)) =
            dialogo_exportar(self.hwnd, &rotulos, &atual)
        else {
            return;
        };
        if marcados.is_empty() {
            mensagem(self.hwnd, "Modo Foco", "Marque pelo menos um perfil.");
            return;
        }
        let escolhidos: Vec<(String, String)> = marcados
            .iter()
            .filter_map(|indice| {
                disponiveis
                    .get(*indice)
                    .map(|(tipo, nome, _)| (tipo.clone(), nome.clone()))
            })
            .collect();
        let Some(pasta) = dialogo_pasta(self.hwnd) else {
            return;
        };
        let mut substituir = false;
        if !juntar {
            let disponiveis = self.ponte.exportacoes_disponiveis();
            let conflito = escolhidos.iter().any(|(tipo, nome)| {
                disponiveis.iter().any(|(t, n, _)| t == tipo && n == nome)
                    && pasta
                        .join(crate::ponte::nome_arquivo_exportacao(tipo, nome))
                        .exists()
            });
            if conflito {
                match dialogo_botoes(
                    self.hwnd,
                    "Exportar perfil",
                    "Já existe arquivo com esse nome na pasta. Substituir ou guardar os dois?",
                    &["Substituir arquivos", "Guardar os dois", "Cancelar"],
                ) {
                    Some(0) => substituir = true,
                    Some(1) => {}
                    _ => return,
                }
            }
        }
        match self.ponte.exportar(&escolhidos, juntar, &pasta, substituir) {
            Ok(arquivos) => mensagem(
                self.hwnd,
                "Modo Foco",
                &format!(
                    "Exportado para:\n{}",
                    arquivos
                        .iter()
                        .map(|a| a.display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            ),
            Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
        }
        self.refresh_listas(true);
    }

    fn importar(&mut self) {
        if self.ponte.foco_ativo {
            mensagem(
                self.hwnd,
                "Modo Foco",
                "Desative o foco para importar perfil.",
            );
            return;
        }
        let Some(caminho) = dialogo_abrir_arquivo(self.hwnd) else {
            return;
        };
        let exportacoes = match self.ponte.validar_importacao_arquivo(&caminho) {
            Ok(exportacoes) => exportacoes,
            Err(erro) => {
                mensagem(self.hwnd, "Importar perfil", &erro);
                return;
            }
        };
        // Nome duplicado pergunta substituir ou guardar os dois,
        // perfil por perfil; cancelar no lote cancela tudo.
        let mut substituicoes: Vec<bool> = Vec::new();
        for exportacao in &exportacoes {
            let tipo = exportacao
                .get("tipo")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let nome = exportacao
                .get("nome")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let existe = if tipo == "foco" {
                self.ponte.nomes_perfis().iter().any(|n| n == nome)
            } else {
                self.ponte.nomes_prioridade().iter().any(|n| n == nome)
            };
            if !existe {
                substituicoes.push(false);
                continue;
            }
            match dialogo_botoes(
                self.hwnd,
                "Importar perfil",
                &format!(
                    "Já existe um perfil {tipo} chamado \"{nome}\". \
                     Substituir o atual ou guardar os dois?"
                ),
                &["Substituir", "Guardar os dois", "Cancelar tudo"],
            ) {
                Some(0) => substituicoes.push(true),
                Some(1) => substituicoes.push(false),
                _ => return,
            }
        }
        self.ponte.aplicar_importacao(&exportacoes, &substituicoes);
        self.prioridade_marcados = self.ponte.niveis_prioridade();
        self.reconstruir_todas();
        mensagem(self.hwnd, "Modo Foco", "Perfil importado.");
    }

    // ---- oferta de vínculo/jogo ----------------------------------

    fn perguntar_oferta(&mut self, oferta: Oferta) {
        self.modal_aberto = true;
        let perfis = self.ponte.nomes_perfis();
        let prioridades = self.ponte.nomes_prioridade();
        let resultado = dialogo_oferta(
            self.hwnd,
            &oferta,
            &perfis,
            &prioridades,
        );
        self.modal_aberto = false;
        if let Some((perfil, prioridade)) = resultado {
            let aceita = Oferta {
                aplicativo: oferta.aplicativo.clone(),
                perfil,
                prioridade,
                jogo: oferta.jogo,
            };
            // Confirmação do que vai fechar, igual ao botão grande.
            self.ponte.selecionar_perfil(&aceita.perfil);
            self.ponte.marcados.insert(aceita.aplicativo.clone());
            match self.ponte.o_que_vai_fechar() {
                Ok(nomes) if !nomes.is_empty() => {
                    let lista = nomes
                        .iter()
                        .take(25)
                        .map(|n| format!("- {n}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !perguntar_sim_nao(
                        self.hwnd,
                        "Ativar foco",
                        &format!(
                            "Fechar estes aplicativos?\n\n{lista}\n\n\
                             Quem tiver trabalho não salvo vai pedir para salvar antes."
                        ),
                    ) {
                        self.reconstruir_pagina(0);
                        return;
                    }
                }
                Ok(_) => {}
                Err(erro) => {
                    mensagem(self.hwnd, "Modo Foco", &erro);
                    return;
                }
            }
            match self.ponte.aceitar_oferta(&aceita) {
                Ok(()) => self.depois_alternar(),
                Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
            }
        }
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

    fn receber_atualizacao(&mut self, disponivel: AtualizacaoDisponivel) {
        if version_parts(&disponivel.versao) <= version_parts(VERSAO) {
            return;
        }
        if self.ponte.foco_ativo {
            return; // nunca rouba tela durante o foco
        }
        if !self.atualizacao_abertura
            && update_silenced(&self.ponte.config, &disponivel.versao)
        {
            return;
        }
        let botoes: &[&str] = if self.atualizacao_abertura {
            &["Sim, atualizar", "Agora não"]
        } else {
            &["Sim, atualizar", "Agora não", "Não perguntar mais desta versão"]
        };
        match dialogo_botoes(
            self.hwnd,
            "Atualização do Modo Foco",
            &format!(
                "Saiu a versão {}. Quer atualizar agora? Seus perfis e \
                 configurações ficam guardados.",
                disponivel.versao
            ),
            botoes,
        ) {
            Some(0) => self.aplicar_atualizacao(disponivel),
            Some(2) => self.ponte.silenciar_atualizacao(&disponivel.versao),
            _ => {}
        }
    }

    fn aplicar_atualizacao(&mut self, disponivel: AtualizacaoDisponivel) {
        if self.ponte.foco_ativo {
            mensagem(
                self.hwnd,
                "Modo Foco",
                "Desative o foco para atualizar.",
            );
            return;
        }
        self.ponte.atualizando = true;
        mensagem(
            self.hwnd,
            "Modo Foco",
            "Baixando a atualização. O Modo Foco fecha e reabre sozinho na versão nova.",
        );
        match atualizacao::baixar_e_trocar(&disponivel) {
            Ok(()) => {
                self.ponte.saiu = true;
                self.fechar_janela();
            }
            Err(erro) => {
                self.ponte.atualizando = false;
                mensagem(self.hwnd, "Atualização", &erro);
            }
        }
    }
}

/// Botão grande azul/vermelho e botões de perigo desenhados à mão.
fn desenhar_botao(desenho: &DRAWITEMSTRUCT) {
    use windows::Win32::Graphics::Gdi::{
        DrawTextW, FillRect, SetBkMode, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    };
    let id = desenho.CtlID as i32;
    let cor = if id == ID_TOGGLE {
        // Azul desativado, vermelho ativo: lido do texto do botão.
        let texto = texto_controle(desenho.hwndItem);
        if texto.starts_with("DESATIVAR") {
            COR_VERMELHO
        } else {
            COR_AZUL
        }
    } else {
        COR_PAINEL
    };
    // SAFETY: HDC e retângulo vivos da mensagem WM_DRAWITEM.
    unsafe {
        let pincel = CreateSolidBrush(COLORREF(cor));
        FillRect(desenho.hDC, &desenho.rcItem, pincel);
        let _ = DeleteObject(pincel.into());
        SetTextColor(desenho.hDC, COLORREF(0x00ff_ffff));
        SetBkMode(desenho.hDC, TRANSPARENT);
        let texto = texto_controle(desenho.hwndItem);
        let mut texto_largo = largo(&texto);
        let mut rect = desenho.rcItem;
        DrawTextW(
            desenho.hDC,
            &mut texto_largo,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

// ---- diálogos modais próprios (janela popup + laço) ---------------

struct Dialogo {
    resultado: Option<i32>,
    texto: String,
    marcados: Vec<usize>,
    juntar: bool,
    perfil: String,
    prioridade: Option<String>,
}

static mut DIALOGO_PTR: *mut Dialogo = std::ptr::null_mut();

fn dialogo() -> Option<&'static mut Dialogo> {
    // SAFETY: só a thread da interface, durante o laço modal do diálogo.
    unsafe {
        if DIALOGO_PTR.is_null() {
            None
        } else {
            Some(&mut *DIALOGO_PTR)
        }
    }
}

extern "system" fn dialogo_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as i32;
            if let Some(d) = dialogo() {
                d.resultado = Some(id);
            }
            // SAFETY: fecha o diálogo modal.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(d) = dialogo() {
                d.resultado = Some(-1);
            }
            // SAFETY: fecha o diálogo modal.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            // SAFETY: wparam é o HDC do controle.
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(hdc, COLORREF(COR_TEXTO));
                SetBkColor(hdc, COLORREF(COR_FUNDO));
                SetBkMode(hdc, TRANSPARENT);
                let pincel = CreateSolidBrush(COLORREF(COR_FUNDO));
                LRESULT(pincel.0 as isize)
            }
        }
        _ => {
            // SAFETY: repassa ao padrão.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

fn criar_dialogo(dono: HWND, titulo: &str, largura: i32, altura: i32) -> HWND {
    let classe_nome = largo("ModoFocoDialogo");
    // SAFETY: módulo do próprio processo.
    let instancia = unsafe { GetModuleHandleW(None) }
        .map(|h| HINSTANCE(h.0))
        .unwrap_or_default();
    // SAFETY: pincel de fundo.
    let pincel = unsafe { CreateSolidBrush(COLORREF(COR_FUNDO)) };
    let classe = WNDCLASSW {
        style: Default::default(),
        lpfnWndProc: Some(dialogo_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instancia,
        hIcon: icone_aplicativo().unwrap_or_default(),
        // SAFETY: cursor padrão.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: pincel,
        lpszMenuName: PCWSTR::null(),
        lpszClassName: pcwstr(&classe_nome),
    };
    // SAFETY: registrar de novo devolve erro ignorado.
    unsafe {
        RegisterClassW(&classe);
    }
    let mut rect_dono = RECT::default();
    // SAFETY: janela dona viva.
    unsafe {
        let _ = GetWindowRect(dono, &mut rect_dono);
    }
    let x = rect_dono.left + ((rect_dono.right - rect_dono.left) - largura) / 2;
    let y = rect_dono.top + 120;
    let titulo_largo = largo(titulo);
    // SAFETY: classe registrada; popup modal sobre a janela principal.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe_nome),
            pcwstr(&titulo_largo),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            largura,
            altura,
            Some(dono),
            None,
            Some(instancia),
            None,
        )
    }
    .unwrap_or_default();
    hwnd
}

fn controle_dialogo(
    pai: HWND,
    classe: &str,
    texto: &str,
    estilo: u32,
    x: i32,
    y: i32,
    largura: i32,
    altura: i32,
    id: i32,
) -> HWND {
    let classe_larga = largo(classe);
    let texto_largo = largo(texto);
    // SAFETY: diálogo pai vivo.
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe_larga),
            pcwstr(&texto_largo),
            windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                estilo | WS_CHILD.0 | WS_VISIBLE.0,
            ),
            x,
            y,
            largura,
            altura,
            Some(pai),
            Some(HMENU(id as isize as *mut std::ffi::c_void)),
            None,
            None,
        )
    }
    .unwrap_or_default();
    if !hwnd.is_invalid() {
        let fonte_dialogo = fonte(15, false);
        // SAFETY: controle recém-criado.
        enviar(hwnd, WM_SETFONT, WPARAM(fonte_dialogo.0 as usize), LPARAM(1));
    }
    hwnd
}

fn rodar_dialogo(dono: HWND, dialogo_estado: &mut Dialogo) {
    // SAFETY: desabilita a dona durante o modal, como MessageBox.
    unsafe {
        let _ = EnableWindow(dono, false);
        DIALOGO_PTR = dialogo_estado;
    }
    let mut msg = MSG::default();
    loop {
        // SAFETY: laço modal do diálogo.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE {
            dialogo_estado.resultado = Some(-1);
            break;
        }
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if dialogo_estado.resultado.is_some() {
            break;
        }
    }
    // SAFETY: reabilita a dona e limpa o ponteiro.
    unsafe {
        DIALOGO_PTR = std::ptr::null_mut();
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
    }
}

fn dialogo_botoes(dono: HWND, titulo: &str, texto: &str, botoes: &[&str]) -> Option<usize> {
    let largura = 560;
    let altura_texto = altura_texto(texto, largura - 36, 1.0);
    let altura = 90 + altura_texto + 60;
    let hwnd = criar_dialogo(dono, titulo, largura, altura);
    if hwnd.is_invalid() {
        return None;
    }
    controle_dialogo(
        hwnd,
        "STATIC",
        texto,
        SS_LEFT,
        18,
        16,
        largura - 36,
        altura_texto,
        -1,
    );
    let mut x = 18;
    for (indice, rotulo) in botoes.iter().enumerate() {
        let largura_botao = if rotulo.len() > 18 { 250 } else { 160 };
        controle_dialogo(
            hwnd,
            "BUTTON",
            rotulo,
            BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
            x,
            altura - 56,
            largura_botao,
            34,
            indice as i32,
        );
        x += largura_botao + 8;
    }
    let mut estado = Dialogo {
        resultado: None,
        texto: String::new(),
        marcados: Vec::new(),
        juntar: true,
        perfil: String::new(),
        prioridade: None,
    };
    rodar_dialogo(dono, &mut estado);
    estado
        .resultado
        .filter(|r| *r >= 0)
        .map(|r| r as usize)
}

fn dialogo_texto(dono: HWND, titulo: &str, rotulo: &str) -> Option<String> {
    let hwnd = criar_dialogo(dono, titulo, 460, 190);
    if hwnd.is_invalid() {
        return None;
    }
    controle_dialogo(hwnd, "STATIC", rotulo, SS_LEFT, 18, 16, 420, 24, -1);
    let edit = controle_dialogo(
        hwnd,
        "EDIT",
        "",
        ES_LEFT as u32 | ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
        18,
        46,
        420,
        30,
        10,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Criar",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        96,
        130,
        34,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Cancelar",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        156,
        96,
        130,
        34,
        1,
    );
    // SAFETY: foco no campo de nome.
    unsafe {
        let _ = SetFocus(Some(edit));
    }
    let mut estado = Dialogo {
        resultado: None,
        texto: String::new(),
        marcados: Vec::new(),
        juntar: true,
        perfil: String::new(),
        prioridade: None,
    };
    // O texto é lido no fechamento pelo id do botão Criar: guarda aqui
    // via leitura antes do laço terminar não dá; lê no WM_COMMAND não.
    // Solução: laço próprio lendo o edit quando resultado chega.
    rodar_dialogo_texto(dono, &mut estado, edit);
    if estado.resultado == Some(0) {
        let nome = estado.texto.trim().to_string();
        if nome.is_empty() {
            None
        } else {
            Some(nome)
        }
    } else {
        None
    }
}

fn rodar_dialogo_texto(dono: HWND, estado: &mut Dialogo, edit: HWND) {
    // SAFETY: modal igual ao rodar_dialogo, lendo o edit ao fechar.
    unsafe {
        let _ = EnableWindow(dono, false);
        DIALOGO_PTR = estado;
    }
    let mut msg = MSG::default();
    loop {
        // SAFETY: laço modal.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        estado.texto = texto_controle(edit);
        if msg.message == WM_KEYDOWN && msg.wParam.0 == 13 {
            estado.resultado = Some(0);
            break;
        }
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if estado.resultado.is_some() {
            break;
        }
    }
    // SAFETY: reabilita a dona.
    unsafe {
        DIALOGO_PTR = std::ptr::null_mut();
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
    }
}

fn dialogo_exportar(
    dono: HWND,
    rotulos: &[String],
    atual: &str,
) -> Option<(Vec<usize>, bool)> {
    let hwnd = criar_dialogo(dono, "Exportar perfil", 520, 460);
    if hwnd.is_invalid() {
        return None;
    }
    controle_dialogo(
        hwnd,
        "STATIC",
        "Marque os perfis para exportar (do jeito que estão salvos):",
        SS_LEFT,
        18,
        14,
        480,
        24,
        -1,
    );
    let lista = controle_dialogo(
        hwnd,
        "LISTBOX",
        "",
        LBS_NOTIFY as u32 | LBS_EXTENDEDSEL as u32 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0,
        18,
        44,
        480,
        260,
        10,
    );
    for (indice, rotulo) in rotulos.iter().enumerate() {
        lista_adicionar(lista, rotulo);
        if rotulo == atual {
            enviar(lista, 0x0185, WPARAM(1), LPARAM(indice as isize)); // LB_SETSEL
        }
    }
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Marcar todos",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        312,
        140,
        32,
        20,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Desmarcar todos",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        166,
        312,
        170,
        32,
        21,
    );
    let juntar = controle_dialogo(
        hwnd,
        "BUTTON",
        "Juntar os perfis marcados num arquivo só",
        BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
        18,
        352,
        480,
        26,
        22,
    );
    definir_marcado(juntar, true);
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Exportar",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        390,
        140,
        34,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Cancelar",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        166,
        390,
        140,
        34,
        1,
    );
    let mut estado = Dialogo {
        resultado: None,
        texto: String::new(),
        marcados: Vec::new(),
        juntar: true,
        perfil: String::new(),
        prioridade: None,
    };
    rodar_dialogo_exportar(dono, &mut estado, lista, juntar, rotulos.len());
    if estado.resultado == Some(0) {
        Some((estado.marcados, estado.juntar))
    } else {
        None
    }
}

fn rodar_dialogo_exportar(
    dono: HWND,
    estado: &mut Dialogo,
    lista: HWND,
    juntar: HWND,
    total: usize,
) {
    // SAFETY: modal com botões Marcar/Desmarcar que não fecham.
    unsafe {
        let _ = EnableWindow(dono, false);
        DIALOGO_PTR = estado;
    }
    let mut msg = MSG::default();
    loop {
        // SAFETY: laço modal.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        match estado.resultado {
            Some(20) => {
                estado.resultado = None;
                // SAFETY: lista viva.
                enviar(lista, 0x0185, WPARAM(1), LPARAM(-1));
            }
            Some(21) => {
                estado.resultado = None;
                // SAFETY: lista viva.
                enviar(lista, 0x0185, WPARAM(0), LPARAM(-1));
            }
            Some(0) => {
                estado.juntar = marcado(juntar);
                estado.marcados = (0..total)
                    .filter(|indice| {
                        enviar(lista, 0x0187, WPARAM(*indice), LPARAM(0)).0 > 0 // LB_GETSEL
                    })
                    .collect();
                break;
            }
            Some(_) => break,
            None => {}
        }
    }
    // SAFETY: reabilita a dona.
    unsafe {
        DIALOGO_PTR = std::ptr::null_mut();
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
    }
}

fn dialogo_oferta(
    dono: HWND,
    oferta: &Oferta,
    perfis: &[String],
    prioridades: &[String],
) -> Option<(String, Option<String>)> {
    let hwnd = criar_dialogo(dono, "Ativar foco?", 540, 330);
    if hwnd.is_invalid() {
        return None;
    }
    let texto = if oferta.jogo {
        format!(
            "{} abriu. Quer ativar o foco com qual perfil?",
            oferta.aplicativo
        )
    } else {
        format!(
            "{} abriu e está vinculado a um perfil. Quer ativar o foco?",
            oferta.aplicativo
        )
    };
    controle_dialogo(hwnd, "STATIC", &texto, SS_LEFT, 18, 16, 500, 44, -1);
    controle_dialogo(hwnd, "STATIC", "Perfil de foco:", SS_LEFT, 18, 70, 140, 24, -1);
    let combo_perfil = controle_dialogo(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
        160,
        66,
        340,
        220,
        10,
    );
    for nome in perfis {
        let nome_largo = largo(nome);
        // SAFETY: combo vivo.
        enviar(
                combo_perfil,
                0x0143,
                WPARAM(0),
                LPARAM(nome_largo.as_ptr() as isize),
            );
    }
    let indice_perfil = perfis.iter().position(|n| n == &oferta.perfil).unwrap_or(0);
    definir_selecao_combo(combo_perfil, indice_perfil as i32);
    controle_dialogo(
        hwnd,
        "STATIC",
        "Prioridade:",
        SS_LEFT,
        18,
        112,
        140,
        24,
        -1,
    );
    let combo_prioridade = controle_dialogo(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
        160,
        108,
        340,
        220,
        11,
    );
    let mut opcoes_prioridade = vec!["Nenhum".to_string()];
    opcoes_prioridade.extend(prioridades.iter().cloned());
    for nome in &opcoes_prioridade {
        let nome_largo = largo(nome);
        // SAFETY: combo vivo.
        enviar(
                combo_prioridade,
                0x0143,
                WPARAM(0),
                LPARAM(nome_largo.as_ptr() as isize),
            );
    }
    let indice_prioridade = oferta
        .prioridade
        .as_ref()
        .and_then(|p| opcoes_prioridade.iter().position(|n| n == p))
        .unwrap_or(0);
    definir_selecao_combo(combo_prioridade, indice_prioridade as i32);
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Ativar foco",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        170,
        160,
        36,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Agora não",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        186,
        170,
        160,
        36,
        1,
    );
    let mut estado = Dialogo {
        resultado: None,
        texto: String::new(),
        marcados: Vec::new(),
        juntar: true,
        perfil: String::new(),
        prioridade: None,
    };
    rodar_dialogo_oferta(
        dono,
        &mut estado,
        combo_perfil,
        combo_prioridade,
        perfis,
        &opcoes_prioridade,
    );
    if estado.resultado == Some(0) {
        Some((estado.perfil, estado.prioridade))
    } else {
        None
    }
}

fn rodar_dialogo_oferta(
    dono: HWND,
    estado: &mut Dialogo,
    combo_perfil: HWND,
    combo_prioridade: HWND,
    perfis: &[String],
    opcoes_prioridade: &[String],
) {
    // SAFETY: modal; lê combos antes de fechar de verdade.
    unsafe {
        let _ = EnableWindow(dono, false);
        DIALOGO_PTR = estado;
    }
    let mut msg = MSG::default();
    loop {
        // SAFETY: laço modal.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        // Lê escolhas antes de despachar o clique que fecha.
        let indice_perfil = selecao_combo(combo_perfil).max(0) as usize;
        let indice_prioridade = selecao_combo(combo_prioridade).max(0) as usize;
        estado.perfil = perfis
            .get(indice_perfil)
            .cloned()
            .unwrap_or_default();
        estado.prioridade = if indice_prioridade == 0 {
            None
        } else {
            opcoes_prioridade.get(indice_prioridade).cloned()
        };
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if estado.resultado.is_some() {
            break;
        }
    }
    // SAFETY: reabilita a dona.
    unsafe {
        DIALOGO_PTR = std::ptr::null_mut();
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
    }
}

fn dialogo_abrir_arquivo(dono: HWND) -> Option<PathBuf> {
    let mut caminho = vec![0u16; 1024];
    let filtro = largo("Perfil do Modo Foco (*.json)\0*.json\0Todos os arquivos\0*.*\0");
    let titulo = largo("Importar perfil");
    let mut arquivo = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: dono,
        lpstrFilter: pcwstr(&filtro),
        lpstrFile: PWSTR(caminho.as_mut_ptr()),
        nMaxFile: caminho.len() as u32,
        lpstrTitle: pcwstr(&titulo),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: estrutura viva; buffer de caminho vivo durante o diálogo.
    let ok = unsafe { GetOpenFileNameW(&mut arquivo) };
    if !ok.as_bool() {
        return None;
    }
    let texto = String::from_utf16_lossy(&caminho);
    let caminho_texto = texto.trim_end_matches('\0').to_string();
    if caminho_texto.is_empty() {
        None
    } else {
        Some(PathBuf::from(caminho_texto))
    }
}

fn dialogo_pasta(dono: HWND) -> Option<PathBuf> {
    // Salvar como: o nome escolhido vira a pasta de destino dos
    // arquivos exportados (a pasta do caminho escolhido).
    let mut caminho = vec![0u16; 1024];
    let padrao = largo("modo-foco-perfis.json");
    caminho[..padrao.len()].copy_from_slice(&padrao);
    let filtro = largo("Perfil do Modo Foco (*.json)\0*.json\0");
    let titulo = largo("Exportar perfil — escolha a pasta");
    let mut arquivo = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: dono,
        lpstrFilter: pcwstr(&filtro),
        lpstrFile: PWSTR(caminho.as_mut_ptr()),
        nMaxFile: caminho.len() as u32,
        lpstrTitle: pcwstr(&titulo),
        Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_OVERWRITEPROMPT,
        ..Default::default()
    };
    // SAFETY: estrutura e buffer vivos durante o diálogo.
    let ok = unsafe { GetSaveFileNameW(&mut arquivo) };
    if !ok.as_bool() {
        return None;
    }
    let texto = String::from_utf16_lossy(&caminho);
    let caminho_texto = texto.trim_end_matches('\0').to_string();
    PathBuf::from(caminho_texto)
        .parent()
        .map(|p| p.to_path_buf())
}
