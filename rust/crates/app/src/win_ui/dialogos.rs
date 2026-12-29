//! Diálogos do produto, no mesmo acabamento escuro: mensagem, Sim/Não,
//! pedir nome, confirmação destrutiva, exportar perfis, oferta de
//! vínculo, atualização. Uma janela só, desenhada como a principal, com
//! caixa de texto nativa quando pede digitação, e os mesmos textos do
//! Python. Também os seletores de arquivo/pasta do Windows.

use super::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowRect, MessageBoxW, SetForegroundWindow, IDYES, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, SM_CXSCREEN,
    SM_CYSCREEN, SWP_NOSIZE, SW_SHOWNA, WS_CAPTION, WS_POPUP, WS_SYSMENU,
};

/// Uma linha do diálogo (medida com a fonte real antes de abrir).
#[derive(Clone)]
pub(crate) enum Linha {
    /// Título interno 14 pt (vermelho quando o diálogo é destrutivo).
    Titulo(String),
    /// Parágrafo que quebra linha.
    Paragrafo(String),
    /// Lista com travessão, como as confirmações do Python.
    Lista(Vec<String>),
    /// Texto apagado (detalhe).
    Nota(String),
    /// Rótulo + caixa de texto nativa.
    Campo { rotulo: String, valor: String, regra: Option<TipoCaixa> },
    /// Caixinha de marcação.
    Caixa { texto: String, marcado: bool },
    /// Rótulo + caixa de escolha.
    Combo { rotulo: String, opcoes: Vec<String>, selecionado: usize },
}

#[derive(Clone)]
pub(crate) struct BotaoDlg {
    pub(crate) texto: String,
    pub(crate) estilo: EstiloBotao,
}

impl BotaoDlg {
    pub(crate) fn novo(texto: &str, estilo: EstiloBotao) -> BotaoDlg {
        BotaoDlg {
            texto: texto.to_string(),
            estilo,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Spec {
    /// Título da janela.
    pub(crate) titulo: String,
    pub(crate) linhas: Vec<Linha>,
    pub(crate) botoes: Vec<BotaoDlg>,
    /// Botão do Enter.
    pub(crate) padrao: usize,
    /// Botão do Esc / X (None = fecha sem escolha).
    pub(crate) cancelar: Option<usize>,
    /// Largura lógica do texto.
    pub(crate) largura: i32,
    pub(crate) titulo_vermelho: bool,
    /// Oferta de vínculo: trocar o perfil de foco marca a prioridade ligada.
    pub(crate) sincronizar_oferta: bool,
    /// Prioridades ligadas a cada perfil de foco (só na oferta).
    pub(crate) ligadas: Vec<(String, Vec<String>)>,
    /// Exigir pelo menos uma caixinha marcada (menos a última) no botão principal.
    pub(crate) exigir_marcado: bool,
    /// O que cada botão faz ao ser clicado (na ordem).
    pub(crate) acoes: Vec<AcaoBotao>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AcaoBotao {
    Fechar,
    MarcarTodos,
    DesmarcarTodos,
}

#[derive(Clone, Debug)]
pub(crate) struct Resultado {
    pub(crate) botao: usize,
    pub(crate) campos: Vec<String>,
    pub(crate) caixas: Vec<bool>,
    pub(crate) combos: Vec<usize>,
}

struct Estado {
    hwnd: HWND,
    #[allow(dead_code)]
    dono: HWND,
    tela: Option<Tela>,
    spec: Spec,
    /// Clicáveis: (tipo 0 caixa / 1 combo / 2 botão, índice, retângulo).
    alvos: Vec<(u8, usize, RECT)>,
    caixas: Vec<bool>,
    combos: Vec<usize>,
    combo_aberto: Option<usize>,
    hover: Option<(u8, usize)>,
    foco: usize,
    edit: Option<HWND>,
    ordem_foco: Vec<(u8, usize)>,
    resultado: Option<Resultado>,
    /// Erro de validação mostrado embaixo dos botões, sem pop-up.
    erro: Option<String>,
}

static mut PILHA: Vec<*mut Estado> = Vec::new();

#[allow(static_mut_refs)]
fn estado_de(hwnd: HWND) -> Option<&'static mut Estado> {
    unsafe {
        for ptr in PILHA.iter().rev() {
            let e = &mut **ptr;
            if e.hwnd == hwnd {
                return Some(e);
            }
        }
        None
    }
}

pub(crate) fn escala_de(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) as f32 / 96.0 }
    .max(0.5)
}

/// Abre o diálogo modal sobre o dono e devolve a escolha.
pub(crate) fn abrir(dono: HWND, spec: Spec) -> Option<Resultado> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let escala = escala_de(dono);
    let classe = largo("ModoFocoDialogo");
    let instancia = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    unsafe {
        let classe_janela = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(procedimento),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instancia.into(),
            hIcon: janela().and_then(|j| j.icone).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: pcwstr(&classe),
        };
        RegisterClassW(&classe_janela);
    }
    let n_caixas = spec.linhas.iter().filter(|l| matches!(l, Linha::Caixa { .. })).count();
    let n_combos = spec.linhas.iter().filter(|l| matches!(l, Linha::Combo { .. })).count();
    let mut caixas = vec![false; n_caixas];
    let mut combos = vec![0usize; n_combos];
    let (mut i_caixa, mut i_combo) = (0, 0);
    for linha in &spec.linhas {
        match linha {
            Linha::Caixa { marcado, .. } => {
                caixas[i_caixa] = *marcado;
                i_caixa += 1;
            }
            Linha::Combo { selecionado, .. } => {
                combos[i_combo] = *selecionado;
                i_combo += 1;
            }
            _ => {}
        }
    }
    let mut estado = Box::new(Estado {
        hwnd: HWND::default(),
        dono,
        tela: None,
        spec,
        alvos: Vec::new(),
        caixas,
        combos,
        combo_aberto: None,
        hover: None,
        foco: 0,
        edit: None,
        ordem_foco: Vec::new(),
        resultado: None,
        erro: None,
    });
    let (largura, altura) = medir(&estado, escala);
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe),
            pcwstr(&largo(&estado.spec.titulo)),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            0,
            0,
            largura,
            altura,
            Some(dono),
            None,
            Some(instancia.into()),
            None,
        )
    }
    .ok()?;
    estado.hwnd = hwnd;
    unsafe {
        let escuro: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const i32 as *const _, 4);
        let hdc = windows::Win32::Graphics::Gdi::GetDC(Some(hwnd));
        let mut cliente = RECT::default();
        let _ = GetClientRect(hwnd, &mut cliente);
        estado.tela = Some(Tela::nova(cliente.right.max(1), cliente.bottom.max(1), escala, hdc));
        windows::Win32::Graphics::Gdi::ReleaseDC(Some(hwnd), hdc);
        // No meio do dono, no terço superior (como os pop-ups do Python).
        let mut dono_rect = RECT::default();
        let (x, y) = if GetWindowRect(dono, &mut dono_rect).is_ok() && largura_ret(dono_rect) > 0 {
            (
                dono_rect.left + (largura_ret(dono_rect) - largura) / 2,
                dono_rect.top + (altura_ret(dono_rect) - altura) / 3,
            )
        } else {
            ((GetSystemMetrics(SM_CXSCREEN) - largura) / 2, (GetSystemMetrics(SM_CYSCREEN) - altura) / 3)
        };
        let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOZORDER | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE | SWP_NOSIZE);
        let ptr = Box::into_raw(estado);
        #[allow(static_mut_refs)]
        PILHA.push(ptr);
        if let Some(j) = janela() {
            j.modais_abertos += 1;
        }
        criar_edit(&mut *ptr);
        let _ = EnableWindow(dono, false);
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        let _ = SetForegroundWindow(hwnd);
        // Com caixa de texto, ela nasce com o foco e o texto selecionado.
        if let Some(edit) = (*ptr).edit {
            let _ = SetFocus(Some(edit));
        } else {
            let _ = SetFocus(Some(hwnd));
        }
        // Laço modal: o dono espera desabilitado até a escolha.
        diagnostico("dialogo", &(*ptr).spec.titulo.clone());
        let mut msg = MSG::default();
        loop {
            let r = GetMessageW(&mut msg, None, 0, 0).0;
            if r == -1 {
                break;
            }
            if r == 0 {
                // WM_QUIT e da janela principal: devolve para o laco dela.
                PostQuitMessage(0);
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if (*ptr).resultado.is_some() {
                break;
            }
        }
        let estado_final = Box::from_raw(ptr);
        #[allow(static_mut_refs)]
        PILHA.retain(|p| *p != ptr);
        if estado_final.resultado.is_none() {
            let _ = DestroyWindow(estado_final.hwnd);
        }
        if let Some(j) = janela() {
            j.modais_abertos = j.modais_abertos.saturating_sub(1);
        }
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
        let _ = SetFocus(Some(dono));
        drop(estado_final.tela);
        estado_final.resultado.clone()
    }
}

/// Caixa de texto nativa (quando há `Linha::Campo`).
fn criar_edit(e: &mut Estado) {
    let Some(Linha::Campo { valor, regra, .. }) = e.spec.linhas.iter().find(|l| matches!(l, Linha::Campo { .. })) else {
        return;
    };
    let (valor, regra) = (valor.clone(), *regra);
    let instancia = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(largo("EDIT").as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::ES_AUTOHSCROLL as u32)
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::ES_LEFT as u32),
            0,
            0,
            10,
            10,
            Some(e.hwnd),
            Some(HMENU(1 as *mut _)),
            Some(instancia.into()),
            None,
        )
    }
    .unwrap_or_default();
    unsafe {
        if let Some(regra) = regra {
            let _ = regra;
            let _ = SetWindowSubclass(hwnd, Some(super::campo::subclass_campo_dialogo), 2, 0);
        }
        let fonte = e.tela.as_ref().map(|t| t.fontes.pegar(Fonte::Dez)).unwrap_or_default();
        SendMessageW(hwnd, 0x0030, Some(WPARAM(fonte.0 as usize)), Some(LPARAM(1)));
        let _ = SetWindowTextW(hwnd, PCWSTR(largo(&valor).as_ptr()));
        let _ = SendMessageW(hwnd, EM_SETSEL as u32, Some(WPARAM(0)), Some(LPARAM(valor.len() as isize)));
    }
    e.edit = Some(hwnd);
}

/// Mede o conteúdo com a fonte real e devolve o tamanho da janela.
fn medir(e: &Estado, escala: f32) -> (i32, i32) {
    unsafe {
        let hdc = windows::Win32::Graphics::Gdi::GetDC(None);
        let mut tela = Tela::nova(4, 4, escala, hdc);
        let largura_texto = px(escala, e.spec.largura);
        let mut altura = px(escala, 18);
        let mut maior = 0i32;
        for linha in &e.spec.linhas {
            match linha {
                Linha::Titulo(t) => {
                    maior = maior.max(tela.medir(Fonte::Titulo, t).cx);
                    altura += tela.altura_linha(Fonte::Titulo) + px(escala, 6);
                }
                Linha::Paragrafo(t) | Linha::Nota(t) => {
                    let m = tela.medir_quebra(Fonte::Dez, t, largura_texto);
                    maior = maior.max(m.cx);
                    altura += m.cy + px(escala, 8);
                }
                Linha::Lista(itens) => {
                    for item in itens {
                        let m = tela.medir_quebra(Fonte::Dez, item, largura_texto - px(escala, 16));
                        maior = maior.max(m.cx + px(escala, 16));
                        altura += m.cy + px(escala, 2);
                    }
                    altura += px(escala, 8);
                }
                Linha::Campo { rotulo, .. } => {
                    maior = maior.max(tela.medir(Fonte::Dez, rotulo).cx);
                    altura += tela.altura_linha(Fonte::Dez) + px(escala, 6) + px(escala, CAMPO_ALTURA) + px(escala, 8);
                }
                Linha::Caixa { texto, .. } => {
                    let m = tela.medir_quebra(Fonte::Dez, texto, largura_texto - px(escala, 24));
                    maior = maior.max(m.cx + px(escala, 24));
                    altura += m.cy.max(px(escala, CAIXINHA)) + px(escala, 8);
                }
                Linha::Combo { rotulo, opcoes, .. } => {
                    let mut w = tela.medir(Fonte::Dez, rotulo).cx + px(escala, 8);
                    for o in opcoes {
                        w = w.max(tela.medir(Fonte::Dez, o).cx + px(escala, COMBO_SETA + 16));
                    }
                    maior = maior.max(w);
                    altura += px(escala, COMBO_ALTURA) + px(escala, 8);
                }
            }
        }
        let mut largura_botoes = 0;
        for b in &e.spec.botoes {
            largura_botoes += largura_botao(&mut tela, escala, &b.texto, false) + px(escala, 8);
        }
        maior = maior.max(largura_botoes);
        altura += px(escala, 10) + px(escala, BOTAO_ALTURA) + px(escala, 18);
        drop(tela);
        windows::Win32::Graphics::Gdi::ReleaseDC(None, hdc);
        let largura = (maior + px(escala, 36)).min(px(escala, 760));
        (largura + px(escala, 16), altura + px(escala, 39))
    }
}

#[allow(static_mut_refs)]
unsafe extern "system" fn procedimento(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(e) = estado_de(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            desenhar(e, hdc);
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            let novo = e.alvos.iter().find(|(_, _, r)| contem(*r, x, y)).map(|(t, i, _)| (*t, *i));
            if novo != e.hover {
                e.hover = novo;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_LBUTTONUP => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            if let Some((tipo, indice, _)) = e.alvos.iter().find(|(_, _, r)| contem(*r, x, y)) {
                let (tipo, indice) = (*tipo, *indice);
                clicar(e, tipo, indice);
            }
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            let _ = windows::Win32::Graphics::Gdi::SetTextColor(hdc, COLORREF(COR_TEXTO));
            let _ = windows::Win32::Graphics::Gdi::SetBkColor(hdc, COLORREF(COR_SUPERFICIE));
            static mut PINCEL: usize = 0;
            if PINCEL == 0 {
                PINCEL = CreateSolidBrush(COLORREF(COR_SUPERFICIE)).0 as usize;
            }
            return LRESULT(PINCEL as isize);
        }
        WM_KEYDOWN => {
            match wparam.0 as usize {
                VK_ESCAPE => concluir(e, e.spec.cancelar.unwrap_or(e.spec.padrao)),
                VK_RETURN => {
                    // Enter numa caixinha/combo alterna; na caixa de texto ou
                    // nos botões aciona o botão principal.
                    if let Some((t, i)) = e.ordem_foco.get(e.foco) {
                        match *t {
                            0 | 1 => clicar(e, *t, *i),
                            2 => concluir(e, *i),
                            _ => concluir(e, e.spec.padrao),
                        }
                    } else {
                        concluir(e, e.spec.padrao);
                    }
                }
                VK_TAB => {
                    let n = e.ordem_foco.len();
                    if n > 0 {
                        e.foco = (e.foco + 1) % n;
                        posicionar_foco(e);
                    }
                }
                VK_SPACE => {
                    if let Some((t, i)) = e.ordem_foco.get(e.foco) {
                        clicar(e, *t, *i);
                    }
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            concluir(e, e.spec.cancelar.unwrap_or(e.spec.padrao));
            return LRESULT(0);
        }
        WM_COMBO_ESCOLHEU => {
            let indice = lparam.0 as usize;
            if let Some(i) = e.combo_aberto.take() {
                if let Some(c) = e.combos.get_mut(i) {
                    *c = indice;
                }
                if e.spec.sincronizar_oferta && i == 0 {
                    // Pai marcado, filho junto: prioridade ligada ao perfil de foco.
                    if let Some(Linha::Combo { opcoes, .. }) = e.spec.linhas.iter().find(|l| matches!(l, Linha::Combo { .. })) {
                        if let Some(perfil) = opcoes.get(indice) {
                            let ligada = e
                                .spec
                                .ligadas
                                .iter()
                                .find(|(p, _)| p == perfil)
                                .and_then(|(_, l)| l.first().cloned());
                            let novo = ligada.as_deref().and_then(|l| opcoes_posicao(&e.spec, 1, l)).unwrap_or(0);
                            if let Some(c) = e.combos.get_mut(1) {
                                *c = novo;
                            }
                        }
                    }
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn opcoes_posicao(spec: &Spec, combo: usize, texto: &str) -> Option<usize> {
    let mut k = 0;
    for linha in &spec.linhas {
        if let Linha::Combo { opcoes, .. } = linha {
            if k == combo {
                return opcoes.iter().position(|o| o == texto);
            }
            k += 1;
        }
    }
    None
}

fn clicar(e: &mut Estado, tipo: u8, indice: usize) {
    match tipo {
        0 => {
            if let Some(c) = e.caixas.get_mut(indice) {
                *c = !*c;
            }
            unsafe {
                let _ = InvalidateRect(Some(e.hwnd), None, false);
            }
        }
        1 => {
            let (opcoes, selecionado, rect) = {
                let mut k = 0;
                let mut achado = None;
                for linha in &e.spec.linhas {
                    if let Linha::Combo { opcoes, .. } = linha {
                        if k == indice {
                            achado = Some(opcoes.clone());
                        }
                        k += 1;
                    }
                }
                let r = e.alvos.iter().find(|(t, i, _)| *t == 1 && *i == indice).map(|(_, _, r)| *r).unwrap_or_default();
                (achado.unwrap_or_default(), e.combos.get(indice).copied().unwrap_or(0), r)
            };
            let mut origem = POINT { x: rect.left, y: rect.top };
            unsafe {
                let _ = ClientToScreen(e.hwnd, &mut origem);
            }
            let rect_tela = RECT {
                left: origem.x,
                top: origem.y,
                right: origem.x + largura_ret(rect),
                bottom: origem.y + altura_ret(rect),
            };
            e.combo_aberto = Some(indice);
            e.foco = e.ordem_foco.iter().position(|(t, i)| *t == 1 && *i == indice).unwrap_or(e.foco);
            super::combo::abrir(e.hwnd, super::combo::AlvoCombo::Dialogo(indice), opcoes, selecionado, rect_tela, e.escala(), HFONT::default());
        }
        2 => {
            let acao = e.spec.acoes.get(indice).copied().unwrap_or(AcaoBotao::Fechar);
            match acao {
                AcaoBotao::Fechar => concluir(e, indice),
                AcaoBotao::MarcarTodos | AcaoBotao::DesmarcarTodos => {
                    // Só as caixinhas de perfil (a última é "juntar num arquivo só").
                    let n = e.caixas.len().saturating_sub(1);
                    for c in e.caixas.iter_mut().take(n) {
                        *c = acao == AcaoBotao::MarcarTodos;
                    }
                    e.erro = None;
                    unsafe {
                        let _ = InvalidateRect(Some(e.hwnd), None, false);
                    }
                }
            }
        }
        _ => {}
    }
}

impl Estado {
    fn escala(&self) -> f32 {
        self.tela.as_ref().map(|t| t.fontes.escala).unwrap_or(1.0)
    }
}

fn concluir(e: &mut Estado, botao: usize) {
    if e.combo_aberto.is_some() {
        return;
    }
    if e.spec.exigir_marcado && botao == e.spec.padrao {
        let n = e.caixas.len().saturating_sub(1);
        if !e.caixas.iter().take(n).any(|c| *c) {
            e.erro = Some("Marque pelo menos um perfil para exportar.".to_string());
            unsafe {
                let _ = InvalidateRect(Some(e.hwnd), None, false);
            }
            return;
        }
    }
    let campos: Vec<String> = e.edit.map(super::campo::ler_texto).into_iter().collect();
    e.resultado = Some(Resultado {
        botao,
        campos,
        caixas: e.caixas.clone(),
        combos: e.combos.clone(),
    });
    unsafe {
        let _ = DestroyWindow(e.hwnd);
    }
}

fn posicionar_foco(e: &mut Estado) {
    unsafe {
        let _ = InvalidateRect(Some(e.hwnd), None, false);
        if let Some((t, _)) = e.ordem_foco.get(e.foco) {
            if *t == 3 {
                if let Some(hwnd) = e.edit {
                    let _ = SetFocus(Some(hwnd));
                }
            } else {
                let _ = SetFocus(Some(e.hwnd));
            }
        }
    }
}

fn desenhar(e: &mut Estado, hdc: HDC) {
    let Some(tela) = &mut e.tela else {
        return;
    };
    tela.limpar(COR_FUNDO);
    let escala = tela.fontes.escala;
    e.alvos.clear();
    e.ordem_foco.clear();
    let respiro = px(escala, 18);
    let largura_texto = tela.largura - respiro * 2;
    let mut y = respiro;
    let (mut i_caixa, mut i_combo) = (0, 0);
    for linha in &e.spec.linhas {
        match linha {
            Linha::Titulo(t) => {
                tela.texto(Fonte::Titulo, t, respiro, y, if e.spec.titulo_vermelho { COR_VERMELHO_HOVER } else { COR_AZUL_CLARO });
                y += tela.altura_linha(Fonte::Titulo) + px(escala, 6);
            }
            Linha::Paragrafo(t) => {
                let h = tela.altura_quebra(Fonte::Dez, t, largura_texto);
                tela.texto_quebra(Fonte::Dez, t, retangulo(respiro, y, largura_texto, h), COR_TEXTO);
                y += h + px(escala, 8);
            }
            Linha::Nota(t) => {
                let h = tela.altura_quebra(Fonte::Dez, t, largura_texto);
                tela.texto_quebra(Fonte::Dez, t, retangulo(respiro, y, largura_texto, h), COR_TEXTO_APAGADO);
                y += h + px(escala, 8);
            }
            Linha::Lista(itens) => {
                for item in itens {
                    let h = tela.altura_quebra(Fonte::Dez, item, largura_texto - px(escala, 16));
                    tela.texto_quebra(Fonte::Dez, item, retangulo(respiro + px(escala, 16), y, largura_texto - px(escala, 16), h), COR_TEXTO);
                    y += h + px(escala, 2);
                }
                y += px(escala, 8);
            }
            Linha::Campo { rotulo, .. } => {
                tela.texto(Fonte::Dez, rotulo, respiro, y, COR_TEXTO);
                y += tela.altura_linha(Fonte::Dez) + px(escala, 6);
                let r = retangulo(respiro, y, largura_texto, px(escala, CAMPO_ALTURA));
                let em_foco = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == e.edit.unwrap_or_default();
                tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
                tela.contorno(r, if em_foco { COR_AZUL_CLARO } else { COR_BORDA_FORTE }, px(escala, RAIO));
                if let Some(hwnd) = e.edit {
                    unsafe {
                        let _ = SetWindowPos(hwnd, None, r.left + px(escala, 8), r.top + 1, largura_ret(r) - px(escala, 16), altura_ret(r) - 2, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    }
                }
                e.ordem_foco.push((3, 0));
                y += px(escala, CAMPO_ALTURA) + px(escala, 8);
            }
            Linha::Caixa { texto, .. } => {
                let h = tela.altura_quebra(Fonte::Dez, texto, largura_texto - px(escala, 24)).max(px(escala, CAIXINHA));
                let r = retangulo(respiro, y, largura_texto, h);
                desenhar_caixa(
                    tela,
                    escala,
                    r,
                    texto,
                    e.caixas[i_caixa],
                    false,
                    false,
                    EstadoVisual {
                        hover: e.hover == Some((0, i_caixa)),
                        foco: e.ordem_foco.get(e.foco) == Some(&(0, i_caixa)),
                        habilitado: true,
                        ..Default::default()
                    },
                );
                e.alvos.push((0, i_caixa, r));
                e.ordem_foco.push((0, i_caixa));
                y += h + px(escala, 8);
                i_caixa += 1;
            }
            Linha::Combo { rotulo, opcoes, .. } => {
                let w_rotulo = tela.medir(Fonte::Dez, rotulo).cx;
                let altura_linha = tela.altura_linha(Fonte::Dez);
                tela.texto(Fonte::Dez, rotulo, respiro, y + (px(escala, COMBO_ALTURA) - altura_linha) / 2, COR_TEXTO);
                let mut w = 0;
                for o in opcoes {
                    w = w.max(tela.medir(Fonte::Dez, o).cx + px(escala, COMBO_SETA + 16));
                }
                let r = retangulo(respiro + w_rotulo + px(escala, 8), y, w, px(escala, COMBO_ALTURA));
                desenhar_combo(
                    tela,
                    escala,
                    r,
                    opcoes.get(e.combos[i_combo]).map(|s| s.as_str()).unwrap_or(""),
                    EstadoVisual {
                        hover: e.hover == Some((1, i_combo)),
                        foco: e.ordem_foco.get(e.foco) == Some(&(1, i_combo)),
                        habilitado: true,
                        ..Default::default()
                    },
                    e.combo_aberto == Some(i_combo),
                );
                e.alvos.push((1, i_combo, r));
                e.ordem_foco.push((1, i_combo));
                y += px(escala, COMBO_ALTURA) + px(escala, 8);
                i_combo += 1;
            }
        }
    }
    y += px(escala, 10);
    let mut x = respiro;
    for (i, b) in e.spec.botoes.iter().enumerate() {
        let w = largura_botao(tela, escala, &b.texto, false);
        let r = retangulo(x, y, w, px(escala, BOTAO_ALTURA));
        desenhar_botao(
            tela,
            escala,
            r,
            &b.texto,
            b.estilo,
            EstadoVisual {
                hover: e.hover == Some((2, i)),
                foco: e.ordem_foco.get(e.foco) == Some(&(2, i)) || (e.ordem_foco.is_empty() && i == e.spec.padrao),
                habilitado: true,
                ..Default::default()
            },
        );
        e.alvos.push((2, i, r));
        e.ordem_foco.push((2, i));
        x += w + px(escala, 8);
    }
    if e.foco >= e.ordem_foco.len() {
        e.foco = e.ordem_foco.len().saturating_sub(1);
    }
    if let Some(erro) = &e.erro {
        let h = tela.altura_quebra(Fonte::Dez, erro, largura_texto);
        tela.texto_quebra(Fonte::Dez, erro, retangulo(respiro, y + px(escala, BOTAO_ALTURA) + px(escala, 4), largura_texto, h), COR_ERRO);
    }
    tela.apresentar(hdc);
}

// ---- seletores de arquivo/pasta -----------------------------------------

pub(crate) fn dialogo_abrir_arquivo(dono: HWND) -> Option<PathBuf> {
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
    let ok = unsafe { GetOpenFileNameW(&mut arquivo) };
    if !ok.as_bool() {
        return None;
    }
    let texto = String::from_utf16_lossy(&caminho);
    let caminho_texto = texto.trim_end_matches('\0').to_string();
    (!caminho_texto.is_empty()).then(|| PathBuf::from(caminho_texto))
}

pub(crate) fn dialogo_salvar_arquivo(dono: HWND, titulo: &str, nome_inicial: &str) -> Option<PathBuf> {
    let mut caminho = vec![0u16; 1024];
    let padrao = largo_sem_zero(nome_inicial);
    caminho[..padrao.len()].copy_from_slice(&padrao);
    let filtro = largo("Perfis do Modo Foco (*.json)\0*.json\0Todos os arquivos\0*.*\0");
    let titulo = largo(titulo);
    let extensao = largo("json");
    let mut arquivo = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: dono,
        lpstrFilter: pcwstr(&filtro),
        lpstrFile: PWSTR(caminho.as_mut_ptr()),
        nMaxFile: caminho.len() as u32,
        lpstrDefExt: pcwstr(&extensao),
        lpstrTitle: pcwstr(&titulo),
        Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_OVERWRITEPROMPT,
        ..Default::default()
    };
    let ok = unsafe { GetSaveFileNameW(&mut arquivo) };
    if !ok.as_bool() {
        return None;
    }
    let texto = String::from_utf16_lossy(&caminho);
    let caminho_texto = texto.trim_end_matches('\0').to_string();
    (!caminho_texto.is_empty()).then(|| PathBuf::from(caminho_texto))
}

/// Seletor de pasta do Windows (IFileOpenDialog com FOS_PICKFOLDERS).
pub(crate) fn dialogo_pasta(dono: HWND, titulo: &str) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialogo: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialogo.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).ok()?;
        let titulo_largo = largo(titulo);
        dialogo.SetTitle(pcwstr(&titulo_largo)).ok()?;
        dialogo.Show(Some(dono)).ok()?;
        let item = dialogo.GetResult().ok()?;
        let nome = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let texto = nome.to_string().ok()?;
        CoTaskMemFree(Some(nome.0 as *const _));
        let caminho = PathBuf::from(&texto);
        (!texto.is_empty()).then_some(caminho)
    }
}

// ---- atalhos dos diálogos do produto --------------------------------------

/// Caixa nativa do Windows para as mensagens e confirmações Sim/Não — o
/// mesmo `messagebox` do Python (e o que o teste externo clica). O timer
/// da janela continua rodando atrás; `modal_aberto` evita empilhar.
fn caixa_nativa(dono: HWND, titulo: &str, texto: &str, bandeiras: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE) -> usize {
    // MessageBoxW espera texto terminado em nulo: largo_sem_zero fazia o
    // user32 ler alem do fim do buffer (crash 0xc0000005/0xc000041d).
    let texto_largo = largo(texto);
    let titulo_largo = largo(titulo);
    diagnostico("caixa_nativa", titulo);
    if let Some(j) = janela() {
        j.modais_abertos += 1;
    }
    let resposta = unsafe { MessageBoxW(Some(dono), pcwstr(&texto_largo), pcwstr(&titulo_largo), bandeiras) };
    if let Some(j) = janela() {
        j.modais_abertos = j.modais_abertos.saturating_sub(1);
        j.despertar();
    }
    resposta.0 as usize
}

pub(crate) fn mensagem(dono: HWND, titulo: &str, texto: &str) {
    caixa_nativa(dono, titulo, texto, MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
}

pub(crate) fn mensagem_erro(dono: HWND, titulo: &str, texto: &str) {
    caixa_nativa(dono, titulo, texto, MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
}

pub(crate) fn aviso(dono: HWND, titulo: &str, texto: &str) {
    caixa_nativa(dono, titulo, texto, MB_OK | MB_ICONWARNING | MB_SETFOREGROUND);
}

pub(crate) fn perguntar_sim_nao(dono: HWND, titulo: &str, texto: &str) -> bool {
    caixa_nativa(dono, titulo, texto, MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) == IDYES.0 as usize
}

/// "Novo perfil": nome + Criar (Esc/X cancela), como no Python.
pub(crate) fn pedir_nome(dono: HWND, titulo: &str, rotulo: &str, com_cancelar: bool) -> Option<String> {
    let mut botoes = vec![BotaoDlg::novo("Criar", EstiloBotao::Primario)];
    if com_cancelar {
        botoes.push(BotaoDlg::novo("Cancelar", EstiloBotao::Secundario));
    }
    let botoes_n = 1 + com_cancelar as usize;
    let resultado = abrir(
        dono,
        Spec {
            titulo: titulo.to_string(),
            linhas: vec![Linha::Campo {
                rotulo: rotulo.to_string(),
                valor: String::new(),
                regra: Some(TipoCaixa::NomeLivre),
            }],
            botoes,
            padrao: 0,
            cancelar: if com_cancelar { Some(1) } else { None },
            largura: 320,
            titulo_vermelho: false,
            sincronizar_oferta: false,
            ligadas: Vec::new(),
            exigir_marcado: false,
            acoes: vec![AcaoBotao::Fechar; botoes_n],
        },
    )?;
    (resultado.botao == 0).then(|| resultado.campos.first().cloned().unwrap_or_default())
}

/// Confirmação destrutiva: título vermelho, texto, botão vermelho + Cancelar.
pub(crate) fn confirmar_destrutivo(dono: HWND, titulo: &str, texto: &str, botao: &str) -> bool {
    abrir(
        dono,
        Spec {
            titulo: "Modo Foco".to_string(),
            linhas: vec![Linha::Titulo(titulo.to_string()), Linha::Paragrafo(texto.to_string())],
            botoes: vec![
                BotaoDlg::novo(botao, EstiloBotao::Perigo),
                BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
            ],
            padrao: 1,
            cancelar: Some(1),
            largura: 440,
            titulo_vermelho: true,
            sincronizar_oferta: false,
            ligadas: Vec::new(),
            exigir_marcado: false,
            acoes: vec![AcaoBotao::Fechar; 2],
        },
    )
    .map(|r| r.botao == 0)
    .unwrap_or(false)
}
