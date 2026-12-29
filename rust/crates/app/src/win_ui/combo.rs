//! Caixa de escolha aberta (popup): lista das opções no mesmo estilo
//! escuro, com mouse, roda e teclado (setas, Enter, Esc). Um popup por vez.

use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};
use windows::Win32::Graphics::Gdi::ScreenToClient;

/// Para quem a escolha volta: um item da página ou um combo de diálogo.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum AlvoCombo {
    Item(Id),
    Dialogo(usize),
}

struct Popup {
    hwnd: HWND,
    tela: Option<Tela>,
    opcoes: Vec<String>,
    selecionado: usize,
    hover: Option<usize>,
    alvo: AlvoCombo,
    dono: HWND,
    largura: i32,
    /// Retângulo de cada opção (coordenadas do popup).
    opcoes_ret: Vec<RECT>,
    rolagem: i32,
    altura_opcao: i32,
}

static mut POPUP_PTR: *mut Popup = std::ptr::null_mut();

pub(crate) fn fechar() {
    unsafe {
        if POPUP_PTR.is_null() {
            return;
        }
        let popup = Box::from_raw(POPUP_PTR);
        POPUP_PTR = std::ptr::null_mut();
        let _ = ReleaseCapture();
        let _ = DestroyWindow(popup.hwnd);
        if let Some(j) = janela() {
            j.ui.combo_aberto = None;
            let _ = SetFocus(Some(j.hwnd));
            j.despertar();
        }
    }
}

/// Abre o popup logo abaixo (ou acima) do retângulo do combo na tela.
pub(crate) fn abrir(dono: HWND, alvo: AlvoCombo, opcoes: Vec<String>, selecionado: usize, abaixo_de: RECT, escala: f32, fonte: HFONT) {
    fechar();
    if opcoes.is_empty() {
        return;
    }
    let classe = largo("ModoFocoComboPopup");
    let instancia: HINSTANCE = unsafe { GetModuleHandleW(None).unwrap_or_default() }.into();
    unsafe {
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let classe_janela = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(procedimento),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instancia,
            hIcon: HICON::default(),
            hCursor: cursor,
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: pcwstr(&classe),
        };
        RegisterClassW(&classe_janela);
    }
    // Mede com uma tela temporária para achar a largura certa.
    let mut tela_temp = unsafe {
        let hdc = windows::Win32::Graphics::Gdi::GetDC(Some(dono));
        let t = Tela::nova(4, 4, escala, hdc);
        windows::Win32::Graphics::Gdi::ReleaseDC(Some(dono), hdc);
        t
    };
    let _ = fonte;
    let mut largura = 0;
    for opcao in &opcoes {
        largura = largura.max(tela_temp.medir(Fonte::Dez, opcao).cx);
    }
    let altura_opcao = px(escala, 30);
    let visiveis = opcoes.len().min(10);
    let altura = visiveis as i32 * altura_opcao + px(escala, 8);
    let largura = (largura + px(escala, 32)).max(largura_ret(abaixo_de));
    let mut topo = abaixo_de.bottom;
    let tela_altura = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if topo + altura > tela_altura {
        topo = (abaixo_de.top - altura).max(0);
    }
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe),
            PCWSTR::null(),
            WS_POPUP | WS_VISIBLE,
            abaixo_de.left,
            topo,
            largura,
            altura,
            Some(dono),
            None,
            Some(instancia.into()),
            None,
        )
    }
    .unwrap_or_default();
    let mut popup = Box::new(Popup {
        hwnd,
        tela: None,
        opcoes,
        selecionado,
        hover: None,
        alvo,
        dono,
        largura,
        opcoes_ret: Vec::new(),
        rolagem: 0,
        altura_opcao,
    });
    unsafe {
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let classe_janela = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(procedimento),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instancia,
            hIcon: HICON::default(),
            hCursor: cursor,
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: pcwstr(&classe),
        };
        RegisterClassW(&classe_janela);
        let hdc = windows::Win32::Graphics::Gdi::GetDC(Some(hwnd));
        popup.tela = Some(Tela::nova(largura, altura, escala, hdc));
        windows::Win32::Graphics::Gdi::ReleaseDC(Some(hwnd), hdc);
        POPUP_PTR = Box::into_raw(popup);
        let _ = SetCapture(hwnd);
        let _ = SetFocus(Some(hwnd));
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe extern "system" fn procedimento(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if POPUP_PTR.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let popup = &mut *POPUP_PTR;
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = Default::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(mut tela) = popup.tela.take() {
                desenhar(&mut tela, popup);
                tela.apresentar(hdc);
                popup.tela = Some(tela);
            }
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            let novo = popup.opcoes_ret.iter().position(|r| contem(*r, x, y));
            if novo != popup.hover {
                popup.hover = novo;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_LBUTTONDOWN => return LRESULT(0),
        WM_LBUTTONUP => {
            // Com captura, as coordenadas ja sao do popup. Converter
            // de novo (ScreenToClient) jogava o ponto para fora e o
            // clique virava "fechar sem escolher": nada selecionava.
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            match popup.opcoes_ret.iter().position(|r| contem(*r, x, y)) {
                Some(i) => escolher(i),
                None => fechar(),
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = (wparam.0 >> 16) as i16 as i32;
            let maximo = (popup.opcoes.len() as i32 - 10).max(0);
            popup.rolagem = (popup.rolagem - delta / 120).clamp(0, maximo);
            let _ = InvalidateRect(Some(hwnd), None, false);
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            match wparam.0 as usize {
                VK_ESCAPE => fechar(),
                VK_RETURN => {
                    let i = popup.hover.unwrap_or(popup.selecionado);
                    escolher(i);
                }
                VK_DOWN | VK_UP => {
                    let n = popup.opcoes.len() as i32;
                    let base = popup.hover.unwrap_or(popup.selecionado) as i32;
                    let novo = (base + if wparam.0 as usize == VK_DOWN { 1 } else { n - 1 }) % n;
                    popup.hover = Some(novo as usize);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                _ => {}
            }
            return LRESULT(0);
        }
        WM_KILLFOCUS | WM_CAPTURECHANGED => {
            fechar();
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

thread_local! {
    static ULTIMA_ESCOLHA: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Texto escolhido no popup que acabou de fechar.
pub(crate) fn ultima_escolha() -> Option<String> {
    ULTIMA_ESCOLHA.with(|u| u.borrow_mut().take())
}

fn escolher(indice: usize) {
    unsafe {
        if POPUP_PTR.is_null() {
            return;
        }
        let (dono, alvo, texto) = {
            let p = &*POPUP_PTR;
            (p.dono, p.alvo.clone(), p.opcoes.get(indice).cloned().unwrap_or_default())
        };
        ULTIMA_ESCOLHA.with(|u| *u.borrow_mut() = Some(texto));
        fechar();
        let _ = PostMessageW(Some(dono), WM_COMBO_ESCOLHEU, WPARAM(0), LPARAM(indice as isize));
        let _ = alvo;
    }
}

fn desenhar(tela: &mut Tela, popup: &mut Popup) {
    let escala = tela.fontes.escala;
    tela.limpar(COR_FUNDO);
    let r = retangulo(0, 0, tela.largura, tela.altura);
    tela.arredondado(r, COR_SUPERFICIE, px(escala, 6));
    tela.contorno(r, COR_BORDA_FORTE, px(escala, 6));
    popup.opcoes_ret.clear();
    let mut y = px(escala, 4);
    for (i, opcao) in popup.opcoes.iter().enumerate() {
        if (i as i32) < popup.rolagem || (i as i32) >= popup.rolagem + 10 {
            popup.opcoes_ret.push(retangulo(-10_000, -10_000, 0, 0));
            continue;
        }
        let ret = retangulo(px(escala, 4), y, tela.largura - px(escala, 8), popup.altura_opcao);
        if popup.hover == Some(i) {
            tela.arredondado(ret, COR_BOTAO_HOVER, px(escala, 4));
        } else if popup.selecionado == i {
            tela.arredondado(ret, COR_BOTAO, px(escala, 4));
        }
        let altura_linha = tela.altura_linha(Fonte::Dez);
        tela.texto(Fonte::Dez, opcao, ret.left + px(escala, 10), ret.top + (altura_ret(ret) - altura_linha) / 2, COR_TEXTO);
        if popup.selecionado == i {
            let cx = ret.right - px(escala, 14);
            let cy = ret.top + altura_ret(ret) / 2;
            desenhar_visto_em(tela, cx, cy, COR_AZUL_CLARO, escala);
        }
        popup.opcoes_ret.push(ret);
        y += popup.altura_opcao;
    }
    if popup.opcoes.len() > 10 {
        desenhar_barra_rolagem(tela, escala, retangulo(0, 0, tela.largura, tela.altura), popup.opcoes.len() as i32 * popup.altura_opcao, popup.rolagem * popup.altura_opcao, popup.hover.is_some());
    }
}

fn desenhar_visto_em(tela: &mut Tela, cx: i32, cy: i32, cor: u32, escala: f32) {
    let m = px(escala, 4);
    tela.linha(cx - m, cy, cx - 1, cy + m, cor);
    tela.linha(cx - 1, cy + m, cx + m, cy - m, cor);
    tela.linha(cx - m, cy + 1, cx - 1, cy + m + 1, cor);
    tela.linha(cx - 1, cy + m + 1, cx + m, cy - m + 1, cor);
}

use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SM_CYSCREEN};

