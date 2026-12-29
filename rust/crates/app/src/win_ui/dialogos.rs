//! Diálogos modais próprios sem vazamento GDI, paleta escura #161b22/#1b222c,
//! fonte real Segoe UI Variable (`WM_GETFONT`) e suporte a Escape/Enter.

use std::sync::atomic::{AtomicIsize, Ordering};

use super::*;

static PINCEL_DIALOGO: AtomicIsize = AtomicIsize::new(0);
static PINCEL_DIALOGO_ALT: AtomicIsize = AtomicIsize::new(0);
static FONTE_DIALOGO: AtomicIsize = AtomicIsize::new(0);
static FONTE_DIALOGO_BOLD: AtomicIsize = AtomicIsize::new(0);

fn pincel_dialogo() -> HBRUSH {
    let atual = PINCEL_DIALOGO.load(Ordering::Relaxed);
    if atual != 0 {
        return HBRUSH(atual as *mut std::ffi::c_void);
    }
    // SAFETY: cria um único pincel #161b22 reaproveitado em todos os diálogos modais.
    let novo = unsafe { CreateSolidBrush(COLORREF(COR_SUPERFICIE)) };
    PINCEL_DIALOGO.store(novo.0 as isize, Ordering::Relaxed);
    novo
}

fn pincel_dialogo_alt() -> HBRUSH {
    let atual = PINCEL_DIALOGO_ALT.load(Ordering::Relaxed);
    if atual != 0 {
        return HBRUSH(atual as *mut std::ffi::c_void);
    }
    // SAFETY: cria um único pincel #1b222c para campos de texto e listas.
    let novo = unsafe { CreateSolidBrush(COLORREF(COR_SUPERFICIE_ALT)) };
    PINCEL_DIALOGO_ALT.store(novo.0 as isize, Ordering::Relaxed);
    novo
}

pub(crate) fn fonte_dialogo() -> HFONT {
    let atual = FONTE_DIALOGO.load(Ordering::Relaxed);
    if atual != 0 {
        return HFONT(atual as *mut std::ffi::c_void);
    }
    let nova = fonte(13, false);
    FONTE_DIALOGO.store(nova.0 as isize, Ordering::Relaxed);
    nova
}

pub(crate) fn fonte_dialogo_bold() -> HFONT {
    let atual = FONTE_DIALOGO_BOLD.load(Ordering::Relaxed);
    if atual != 0 {
        return HFONT(atual as *mut std::ffi::c_void);
    }
    let nova = criar_fonte("Segoe UI Variable Text", 13, FW_MEDIUM.0 as i32);
    FONTE_DIALOGO_BOLD.store(nova.0 as isize, Ordering::Relaxed);
    nova
}

pub(crate) fn limpar_recursos_dialogos() {
    let pincel = PINCEL_DIALOGO.swap(0, Ordering::Relaxed);
    let pincel_alt = PINCEL_DIALOGO_ALT.swap(0, Ordering::Relaxed);
    let fnt = FONTE_DIALOGO.swap(0, Ordering::Relaxed);
    let fnt_b = FONTE_DIALOGO_BOLD.swap(0, Ordering::Relaxed);
    // SAFETY: libera os objetos GDI compartilhados ao encerrar o aplicativo.
    unsafe {
        if pincel != 0 {
            let _ = DeleteObject(HBRUSH(pincel as *mut std::ffi::c_void).into());
        }
        if pincel_alt != 0 {
            let _ = DeleteObject(HBRUSH(pincel_alt as *mut std::ffi::c_void).into());
        }
        if fnt != 0 {
            let _ = DeleteObject(HFONT(fnt as *mut std::ffi::c_void).into());
        }
        if fnt_b != 0 {
            let _ = DeleteObject(HFONT(fnt_b as *mut std::ffi::c_void).into());
        }
    }
}

pub(crate) struct Dialogo {
    pub(crate) resultado: Option<i32>,
    pub(crate) texto: String,
    pub(crate) marcados: Vec<usize>,
    pub(crate) juntar: bool,
    pub(crate) perfil: String,
    pub(crate) prioridade: Option<String>,
}

pub(crate) static mut DIALOGO_PTR: *mut Dialogo = std::ptr::null_mut();

pub(crate) fn dialogo() -> Option<&'static mut Dialogo> {
    // SAFETY: só a thread da interface acessa, durante o laço modal do diálogo.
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
            let codigo = ((wparam.0 >> 16) & 0xffff) as u32;
            // Controles de entrada (edit/listbox/combo/checkbox) têm id 10, 11 ou 22;
            // apenas botões de ação (0..9) fecham o diálogo, e 20/21 avisam o laço.
            if codigo == 0 && (id == 20 || id == 21) {
                if let Some(d) = dialogo() {
                    d.resultado = Some(id);
                }
            } else if codigo == 0 && id == 22 {
                if let Some(d) = dialogo() {
                    d.juntar = !d.juntar;
                }
                // SAFETY: repinta a caixa de marcação owner-drawn.
                unsafe {
                    let _ = InvalidateRect(
                        Some(HWND(lparam.0 as *mut std::ffi::c_void)),
                        None,
                        false,
                    );
                }
            } else if codigo == 0 && (0..10).contains(&id) {
                if let Some(d) = dialogo() {
                    d.resultado = Some(id);
                }
                // SAFETY: fecha o diálogo modal.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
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
        WM_DRAWITEM => {
            // SAFETY: lparam aponta para DRAWITEMSTRUCT vivo.
            let desenho = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            if desenho.CtlID == 22 {
                let marcado_juntar = dialogo().map(|d| d.juntar).unwrap_or(true);
                desenhar_controle_custom(
                    desenho,
                    EstiloDesenho::Caixa {
                        fundo: FundoControle::Superficie,
                    },
                    marcado_juntar,
                );
            } else {
                desenhar_botao_dialogo(desenho);
            }
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            // SAFETY: reutiliza o pincel #161b22 em cache (zero vazamento de handle GDI).
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(hdc, COLORREF(COR_TEXTO));
                SetBkColor(hdc, COLORREF(COR_SUPERFICIE));
                SetBkMode(hdc, TRANSPARENT);
                LRESULT(pincel_dialogo().0 as isize)
            }
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            // SAFETY: campos e listas usam #1b222c com texto claro #e6edf3.
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(hdc, COLORREF(COR_TEXTO));
                SetBkColor(hdc, COLORREF(COR_SUPERFICIE_ALT));
                SetBkMode(hdc, OPAQUE);
                LRESULT(pincel_dialogo_alt().0 as isize)
            }
        }
        _ => {
            // SAFETY: repassa ao padrão.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}

pub(crate) fn criar_dialogo(dono: HWND, titulo: &str, largura: i32, altura: i32) -> HWND {
    let classe_nome = largo("ModoFocoDialogo");
    // SAFETY: módulo do próprio processo.
    let instancia = unsafe { GetModuleHandleW(None) }
        .map(|h| HINSTANCE(h.0))
        .unwrap_or_default();
    let classe = WNDCLASSW {
        style: Default::default(),
        lpfnWndProc: Some(dialogo_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instancia,
        hIcon: icone_aplicativo().unwrap_or_default(),
        // SAFETY: cursor padrão.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: pincel_dialogo(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: pcwstr(&classe_nome),
    };
    // SAFETY: registrar de novo devolve erro inofensivo.
    unsafe {
        RegisterClassW(&classe);
    }
    let mut rect_dono = RECT::default();
    // SAFETY: janela dona viva.
    unsafe {
        let _ = GetWindowRect(dono, &mut rect_dono);
    }
    let x = rect_dono.left + ((rect_dono.right - rect_dono.left) - largura) / 2;
    let y = rect_dono.top + 96;
    let titulo_largo = largo(titulo);
    // SAFETY: classe registrada; popup modal sobre a janela principal.
    unsafe {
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
    .unwrap_or_default()
}

pub(crate) fn controle_dialogo(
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
        let hfont = if classe == "BUTTON" && (estilo & BS_OWNERDRAW as u32) != 0 {
            fonte_dialogo_bold()
        } else {
            fonte_dialogo()
        };
        enviar(hwnd, WM_SETFONT, WPARAM(hfont.0 as usize), LPARAM(1));
    }
    hwnd
}

pub(crate) fn rodar_dialogo(dono: HWND, dialogo_hwnd: HWND, dialogo_estado: &mut Dialogo) {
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
            unsafe {
                let _ = DestroyWindow(dialogo_hwnd);
            }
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

pub(crate) fn dialogo_botoes(
    dono: HWND,
    titulo: &str,
    texto: &str,
    botoes: &[&str],
) -> Option<usize> {
    let largura = 560;
    let h_texto = medir_altura_texto(dono, fonte_dialogo(), texto, largura - 36);
    let altura = 82 + h_texto + 62;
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
        h_texto,
        -1,
    );
    let mut x = 18;
    for (indice, rotulo) in botoes.iter().enumerate() {
        let largura_botao = (medir_largura_texto(hwnd, fonte_dialogo_bold(), rotulo) + 28)
            .max(96)
            .min(largura - 36);
        controle_dialogo(
            hwnd,
            "BUTTON",
            rotulo,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            x,
            altura - 64,
            largura_botao,
            32,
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
    rodar_dialogo(dono, hwnd, &mut estado);
    estado
        .resultado
        .filter(|r| *r >= 0)
        .map(|r| r as usize)
}

pub(crate) fn dialogo_texto(dono: HWND, titulo: &str, rotulo: &str) -> Option<String> {
    let hwnd = criar_dialogo(dono, titulo, 460, 186);
    if hwnd.is_invalid() {
        return None;
    }
    controle_dialogo(hwnd, "STATIC", rotulo, SS_LEFT, 18, 16, 420, 22, -1);
    let edit = controle_dialogo(
        hwnd,
        "EDIT",
        "",
        ES_LEFT as u32 | ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
        18,
        44,
        420,
        30,
        10,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Criar",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        18,
        92,
        118,
        32,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Cancelar",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        144,
        92,
        118,
        32,
        1,
    );
    // SAFETY: foco inicial no campo de nome.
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
    rodar_dialogo_texto(dono, hwnd, &mut estado, edit);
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

pub(crate) fn rodar_dialogo_texto(
    dono: HWND,
    dialogo_hwnd: HWND,
    estado: &mut Dialogo,
    edit: HWND,
) {
    // SAFETY: modal lendo o edit antes do fechamento.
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
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_RETURN {
            estado.resultado = Some(0);
            unsafe {
                let _ = DestroyWindow(dialogo_hwnd);
            }
            break;
        }
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE {
            estado.resultado = Some(-1);
            unsafe {
                let _ = DestroyWindow(dialogo_hwnd);
            }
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
