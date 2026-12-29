//! Diálogos modais próprios: base, texto, botões e escolha de arquivo/pasta.

use super::*;

// ---- diálogos modais próprios (janela popup + laço) ---------------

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
        WM_DRAWITEM => {
            // SAFETY: lparam aponta para DRAWITEMSTRUCT vivo.
            let desenho = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            desenhar_botao(desenho);
            LRESULT(1)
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

pub(crate) fn criar_dialogo(dono: HWND, titulo: &str, largura: i32, altura: i32) -> HWND {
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
        let fonte_dialogo = fonte(15, false);
        // SAFETY: controle recém-criado.
        enviar(hwnd, WM_SETFONT, WPARAM(fonte_dialogo.0 as usize), LPARAM(1));
    }
    hwnd
}

pub(crate) fn rodar_dialogo(dono: HWND, dialogo_estado: &mut Dialogo) {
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

pub(crate) fn dialogo_botoes(dono: HWND, titulo: &str, texto: &str, botoes: &[&str]) -> Option<usize> {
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
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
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

pub(crate) fn dialogo_texto(dono: HWND, titulo: &str, rotulo: &str) -> Option<String> {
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
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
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
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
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

pub(crate) fn rodar_dialogo_texto(dono: HWND, estado: &mut Dialogo, edit: HWND) {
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
