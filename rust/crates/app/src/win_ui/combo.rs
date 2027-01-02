//! Caixa de escolha aberta (popup): lista das opções no mesmo estilo
//! escuro, com mouse, roda e teclado (setas, Enter, Esc). Um popup por vez.

use super::*;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};

/// Área útil (sem barra de tarefas) do monitor do ponto, em
/// coordenadas da tela. Diálogo e popup nunca nascem fora dela.
pub(crate) fn area_util_do_ponto(x: i32, y: i32) -> RECT {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return info.rcWork;
        }
        RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}

/// Área útil do monitor da janela dona.
pub(crate) fn area_util_da_janela(hwnd: HWND) -> RECT {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return info.rcWork;
        }
    }
    area_util_do_ponto(0, 0)
}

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
    /// Retângulo de cada opção (coordenadas do popup).
    opcoes_ret: Vec<RECT>,
    pressionado: Option<usize>,
    rolagem: usize,
    visiveis: usize,
    altura_opcao: i32,
    roda_resto: i32,
}

static mut POPUP_PTR: *mut Popup = std::ptr::null_mut();

/// O popup está aberto de verdade? Estado guardado no dono sem
/// popup aberto não pode travar diálogo nem janela.
pub(crate) fn aberto() -> bool {
    unsafe { !POPUP_PTR.is_null() }
}

/// Fecha sem escolher e avisa o dono (diálogo ou janela principal)
/// na hora, para ele limpar o estado de combo aberto. Sem o aviso,
/// Esc no combo deixava o diálogo modal travado para sempre: o
/// estado dizia "combo aberto" e nenhum botão/Esc/X fechava.
pub(crate) fn fechar() {
    fechar_interno(true);
}

static mut FECHANDO_POPUP: bool = false;

fn fechar_interno(avisar_dono: bool) {
    unsafe {
        if POPUP_PTR.is_null() {
            return;
        }
        FECHANDO_POPUP = true;
        let popup = Box::from_raw(POPUP_PTR);
        POPUP_PTR = std::ptr::null_mut();
        let dono = popup.dono;
        let _ = ReleaseCapture();
        let _ = DestroyWindow(popup.hwnd);
        drop(popup);
        if avisar_dono {
            // Síncrono: o dono limpa o estado antes de qualquer
            // tecla seguinte, sem corrida com um combo novo.
            SendMessageW(
                dono,
                WM_COMBO_ESCOLHEU,
                Some(WPARAM(0)),
                Some(LPARAM(-1)),
            );
        }
        let _ = SetFocus(Some(dono));
        if let Some(j) = janela() {
            if dono == j.hwnd {
                j.despertar();
            }
        }
        FECHANDO_POPUP = false;
    }
}

/// Retângulos das opções recalculados agora (abrir/rolar/tecla),
/// não só na pintura: clique antes da primeira pintura e roda +
/// clique escolhem a opção certa.
fn recalcular_opcoes(popup: &mut Popup, largura: i32, escala: f32) {
    popup.opcoes_ret = modo_foco_win::puro_ui::retangulos_opcoes_combo(
        popup.opcoes.len(),
        popup.rolagem,
        popup.visiveis,
        largura,
        popup.altura_opcao,
        px(escala, 4),
    )
    .into_iter()
    .map(|(left, top, right, bottom)| RECT {
        left,
        top,
        right,
        bottom,
    })
    .collect();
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
    drop(tela_temp);
    let altura_opcao = px(escala, 30);
    // Dentro da área útil do monitor do combo, dos dois lados:
    // abaixo, acima ou encolhendo no lado com mais espaço. Antes
    // só olhava a altura da tela principal e vazava pela direita
    // e por baixo da barra de tarefas.
    let area = area_util_do_ponto(abaixo_de.left, abaixo_de.top);
    let largura = (largura + px(escala, 32))
        .max(largura_ret(abaixo_de))
        .min(largura_ret(area).max(1));
    let (x, topo, visiveis) = crate::exibicao::posicao_popup_combo(
        (abaixo_de.left, abaixo_de.top, abaixo_de.right, abaixo_de.bottom),
        largura,
        altura_opcao,
        px(escala, 8),
        opcoes.len(),
        (area.left, area.top, area.right, area.bottom),
    );
    let altura = visiveis as i32 * altura_opcao + px(escala, 8);
    let selecionado = selecionado.min(opcoes.len().saturating_sub(1));
    // Seleção nasce visível, mesmo no fim de uma lista longa.
    let rolagem = crate::exibicao::rolagem_para_mostrar(selecionado, 0, visiveis, opcoes.len());
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe),
            PCWSTR::null(),
            WS_POPUP | WS_VISIBLE,
            x,
            topo,
            largura,
            altura,
            Some(dono),
            None,
            Some(instancia.into()),
            None,
        )
    }
    ;
    // HWND nulo nao grava POPUP_PTR: popup que nao nasceu nao
    // trava modal nem teclado.
    let Ok(hwnd) = hwnd else {
        return;
    };
    if hwnd.is_invalid() {
        return;
    }
    let mut popup = Box::new(Popup {
        hwnd,
        tela: None,
        opcoes,
        selecionado,
        hover: Some(selecionado),
        alvo,
        dono,
        opcoes_ret: Vec::new(),
        pressionado: None,
        rolagem,
        visiveis,
        altura_opcao,
        roda_resto: 0,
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
        recalcular_opcoes(&mut popup, largura, escala);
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
        WM_LBUTTONDOWN => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            match popup.opcoes_ret.iter().position(|r| contem(*r, x, y)) {
                Some(i) => popup.pressionado = Some(i),
                None => fechar(),
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            // Escolhe só com pressionar e soltar na mesma opção.
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            let solto = popup.opcoes_ret.iter().position(|r| contem(*r, x, y));
            let pressionado = popup.pressionado.take();
            if modo_foco_win::puro_ui::clique_completa(pressionado.as_ref(), solto.as_ref()) {
                escolher(solto.unwrap());
            } else if pressionado.is_some() {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = (wparam.0 >> 16) as i16 as i32;
            let (passos, resto) = crate::exibicao::acumular_roda(popup.roda_resto, delta);
            popup.roda_resto = resto;
            let maximo = popup.opcoes.len().saturating_sub(popup.visiveis);
            popup.rolagem = (popup.rolagem as i32 - passos).clamp(0, maximo as i32) as usize;
            let (largura, escala) = popup
                .tela
                .as_ref()
                .map(|t| (t.largura, t.fontes.escala))
                .unwrap_or((0, 1.0));
            recalcular_opcoes(popup, largura, escala);
            let _ = InvalidateRect(Some(hwnd), None, false);
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let repetida = modo_foco_win::puro_ui::tecla_repetida(lparam.0);
            match wparam.0 as usize {
                VK_ESCAPE => {
                    if !repetida {
                        fechar();
                    }
                }
                VK_RETURN => {
                    if !repetida {
                        let i = popup.hover.unwrap_or(popup.selecionado);
                        escolher(i);
                    }
                }
                VK_DOWN | VK_UP => {
                    let n = popup.opcoes.len() as i32;
                    let base = popup.hover.unwrap_or(popup.selecionado) as i32;
                    let novo = (base + if wparam.0 as usize == VK_DOWN { 1 } else { n - 1 }) % n;
                    popup.hover = Some(novo as usize);
                    // Destaque sempre visível, mesmo dando a volta.
                    popup.rolagem = crate::exibicao::rolagem_para_mostrar(
                        novo as usize,
                        popup.rolagem,
                        popup.visiveis,
                        popup.opcoes.len(),
                    );
                    let (largura, escala) = popup
                        .tela
                        .as_ref()
                        .map(|t| (t.largura, t.fontes.escala))
                        .unwrap_or((0, 1.0));
                    recalcular_opcoes(popup, largura, escala);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                _ => {}
            }
            return LRESULT(0);
        }
        WM_KILLFOCUS | WM_CAPTURECHANGED => {
            popup.pressionado = None;
            fechar();
            return LRESULT(0);
        }
        WM_DESTROY => {
            // Destruído por fora (dono fechou): limpa o ponteiro
            // para HWND reusado não cair neste popup morto.
            if !FECHANDO_POPUP && !POPUP_PTR.is_null() && (*POPUP_PTR).hwnd == hwnd {
                let popup = Box::from_raw(POPUP_PTR);
                POPUP_PTR = std::ptr::null_mut();
                drop(popup);
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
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
        // Sem aviso de fechamento: a escolha abaixo é o aviso.
        fechar_interno(false);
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
    recalcular_opcoes(popup, tela.largura, escala);
    for (i, opcao) in popup.opcoes.iter().enumerate() {
        if i < popup.rolagem || i >= popup.rolagem + popup.visiveis {
            continue;
        }
        let ret = popup.opcoes_ret[i];
        if popup.hover == Some(i) {
            tela.arredondado(ret, COR_BOTAO_HOVER, px(escala, 4));
        } else if popup.selecionado == i {
            tela.arredondado(ret, COR_BOTAO, px(escala, 4));
        }
        tela.texto_limitado(
            Fonte::Dez,
            opcao,
            RECT {
                left: ret.left + px(escala, 10),
                right: ret.right - px(escala, 24),
                ..ret
            },
            COR_TEXTO,
            false,
        );
        if popup.selecionado == i {
            let cx = ret.right - px(escala, 14);
            let cy = ret.top + altura_ret(ret) / 2;
            desenhar_visto_em(tela, cx, cy, COR_AZUL_CLARO, escala);
        }
    }
    if popup.opcoes.len() > popup.visiveis {
        desenhar_barra_rolagem(tela, escala, retangulo(0, 0, tela.largura, tela.altura), popup.opcoes.len() as i32 * popup.altura_opcao, popup.rolagem as i32 * popup.altura_opcao, popup.hover.is_some());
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

