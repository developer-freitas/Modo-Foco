//! Diálogos do produto, no mesmo acabamento escuro: mensagem, Sim/Não,
//! pedir nome, confirmação destrutiva, exportar perfis, oferta de
//! vínculo, atualização. Uma janela só, desenhada como a principal, com
//! caixa de texto nativa quando pede digitação, e os mesmos textos do
//! Python. Também os seletores de arquivo do Windows.

use super::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, RestoreDC, SaveDC, SelectClipRgn, PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, GetWindowRect, MessageBoxW, SetForegroundWindow, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, SM_CXSCREEN,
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
    /// Caixinhas obrigatórias (índices na ordem das caixinhas):
    /// o botão principal só conclui com todas marcadas, e o
    /// foco começa na primeira delas.
    pub(crate) caixas_obrigatorias: Vec<usize>,
    /// O que cada botão faz ao ser clicado (na ordem).
    pub(crate) acoes: Vec<AcaoBotao>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AcaoBotao {
    Fechar,
}

#[derive(Clone, Debug)]
pub(crate) struct Resultado {
    pub(crate) botao: usize,
    pub(crate) campos: Vec<String>,
    pub(crate) combos: Vec<usize>,
}

struct Estado {
    hwnd: HWND,
    #[allow(dead_code)]
    dono: HWND,
    tela: Option<Tela>,
    spec: Spec,
    /// Alvos: (tipo 0 caixa / 1 combo / 2 botão / 3 campo, índice,
    /// retângulo, clicável agora — fora da faixa rolável não clica).
    alvos: Vec<(u8, usize, RECT, bool)>,
    caixas: Vec<bool>,
    combos: Vec<usize>,
    combo_aberto: Option<usize>,
    hover: Option<(u8, usize)>,
    foco: usize,
    edits: Vec<HWND>,
    pressionado: Option<(u8, usize)>,
    faixa: RECT,
    ordem_foco: Vec<(u8, usize)>,
    resultado: Option<Resultado>,
    /// Diálogo encerrado (com ou sem escolha): sai do laço modal.
    encerrado: bool,
    /// Erro de validação acima dos botões, sempre visível.
    erro: Option<String>,
    /// Rolagem do texto (caixinhas e botões ficam fixos embaixo).
    rolagem: i32,
    roda_resto: i32,
    altura_conteudo: i32,
    altura_visivel: i32,
    ret_polegar: Option<RECT>,
    /// Arrastando o polegar: (y inicial, rolagem inicial, faixa, trilho).
    arrastando: Option<(i32, i32, i32, i32)>,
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
    // Foco inicial: caixinha obrigatória, senão o campo, senão o
    // Cancelar. Nunca o botão principal/destrutivo: Enter logo ao
    // abrir não exclui nada sem navegação explícita (Tab/clique).
    let foco_inicial = {
        let (mut posicao, mut i_caixa) = (0usize, 0usize);
        let (mut obrigatoria, mut campo) = (None, None);
        for linha in &spec.linhas {
            match linha {
                Linha::Caixa { .. } => {
                    if spec.caixas_obrigatorias.first() == Some(&i_caixa) {
                        obrigatoria = Some(posicao);
                    }
                    i_caixa += 1;
                    posicao += 1;
                }
                Linha::Campo { .. } => {
                    campo = campo.or(Some(posicao));
                    posicao += 1;
                }
                Linha::Combo { .. } => posicao += 1,
                _ => {}
            }
        }
        crate::exibicao::foco_inicial_dialogo(
            obrigatoria,
            campo,
            spec.cancelar,
            spec.padrao,
            posicao,
        )
    };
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
        foco: foco_inicial,
        edits: Vec::new(),
        pressionado: None,
        faixa: RECT::default(),
        ordem_foco: Vec::new(),
        resultado: None,
        encerrado: false,
        erro: None,
        rolagem: 0,
        roda_resto: 0,
        altura_conteudo: 0,
        altura_visivel: 0,
        ret_polegar: None,
        arrastando: None,
    });
    // Teto na área útil do monitor do dono: diálogo maior que a
    // tela rola o texto por dentro, com caixinhas e botões fixos.
    let area = super::combo::area_util_da_janela(dono);
    let (largura_desejada, altura_desejada) = medir(&estado, escala);
    let largura = crate::exibicao::altura_dialogo_limitada(
        largura_desejada,
        largura_ret(area),
        px(escala, 16),
    );
    let altura = crate::exibicao::altura_dialogo_limitada(
        altura_desejada,
        altura_ret(area),
        px(escala, 16),
    );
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
        // No meio do dono, no terço superior (como os pop-ups do
        // Python), preso dentro da área útil do monitor.
        let mut dono_rect = RECT::default();
        let (x, y) = if GetWindowRect(dono, &mut dono_rect).is_ok() && largura_ret(dono_rect) > 0 {
            (
                dono_rect.left + (largura_ret(dono_rect) - largura) / 2,
                dono_rect.top + (altura_ret(dono_rect) - altura) / 3,
            )
        } else {
            ((GetSystemMetrics(SM_CXSCREEN) - largura) / 2, (GetSystemMetrics(SM_CYSCREEN) - altura) / 3)
        };
        let x = crate::exibicao::posicao_na_area_util(x, largura, area.left, largura_ret(area));
        let y = crate::exibicao::posicao_na_area_util(y, altura, area.top, altura_ret(area));
        let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOZORDER | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE | SWP_NOSIZE);
        let ptr = Box::into_raw(estado);
        #[allow(static_mut_refs)]
        PILHA.push(ptr);
        if let Some(j) = janela() {
            j.modais_abertos += 1;
        }
        if !criar_edits(&mut *ptr) {
            // Campo que nao nasceu nao vira texto vazio fingindo
            // sucesso: o dialogo nem abre.
            diagnostico("dialogo", "EDIT nao criado; dialogo abortado");
            #[allow(static_mut_refs)]
            PILHA.retain(|p| *p != ptr);
            if let Some(j) = janela() {
                j.modais_abertos = j.modais_abertos.saturating_sub(1);
            }
            let estado_final = Box::from_raw(ptr);
            let _ = DestroyWindow(estado_final.hwnd);
            return None;
        }
        let _ = EnableWindow(dono, false);
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        let _ = SetForegroundWindow(hwnd);
        // Com caixa de texto, ela nasce com o foco e o texto selecionado.
        if let Some(edit) = (*ptr).edits.first() {
            let _ = SetFocus(Some(*edit));
        } else {
            let _ = SetFocus(Some(hwnd));
        }
        // Laço modal: o dono espera desabilitado até a escolha.
        diagnostico("dialogo", &(*ptr).spec.titulo.clone());
        let mut msg = MSG::default();
        loop {
            let r = GetMessageW(&mut msg, None, 0, 0).0;
            if r == -1 {
                let erro = windows::core::Error::from_thread();
                diagnostico("dialogo GetMessageW erro", &format!("{} ({:?})", erro.code(), erro.message()));
                break;
            }
            if r == 0 {
                // WM_QUIT e da janela principal: devolve para o laco dela.
                PostQuitMessage(0);
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if (*ptr).encerrado {
                break;
            }
        }
        let estado_final = Box::from_raw(ptr);
        #[allow(static_mut_refs)]
        PILHA.retain(|p| *p != ptr);
        if !estado_final.encerrado {
            let _ = DestroyWindow(estado_final.hwnd);
        }
        if let Some(j) = janela() {
            j.modais_abertos = j.modais_abertos.saturating_sub(1);
        }
        // Dialogo aninhado: so reabilita o dono se nenhum outro
        // modal sobre o mesmo dono continua aberto.
        #[allow(static_mut_refs)]
        let outro_modal_no_dono = PILHA.iter().any(|p| (**p).dono == dono);
        if !outro_modal_no_dono {
            let _ = EnableWindow(dono, true);
            let _ = SetForegroundWindow(dono);
            let _ = SetFocus(Some(dono));
        }
        drop(estado_final.tela);
        estado_final.resultado.clone()
    }
}

/// Caixas de texto nativas: uma por `Linha::Campo`, cada uma
/// com a sua regra. `false` se alguma não nasceu.
fn criar_edits(e: &mut Estado) -> bool {
    let campos: Vec<(String, TipoCaixa)> = e
        .spec
        .linhas
        .iter()
        .filter_map(|l| match l {
            Linha::Campo { valor, regra, .. } => {
                Some((valor.clone(), regra.unwrap_or(TipoCaixa::NomeLivre)))
            }
            _ => None,
        })
        .collect();
    let instancia = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    for (i, (valor, regra)) in campos.iter().enumerate() {
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(largo("EDIT").as_ptr()),
                PCWSTR::null(),
                WS_CHILD | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::ES_AUTOHSCROLL as u32)
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::ES_LEFT as u32),
                0,
                0,
                10,
                10,
                Some(e.hwnd),
                Some(HMENU((i + 1) as *mut _)),
                Some(instancia.into()),
                None,
            )
        };
        let Ok(hwnd) = hwnd else {
            return false;
        };
        if hwnd.is_invalid() {
            return false;
        }
        unsafe {
            super::campo::registrar_regra_dialogo(hwnd, *regra);
            let _ = SetWindowSubclass(hwnd, Some(super::campo::subclass_campo_dialogo), 2, 0);
            let fonte = e.tela.as_ref().map(|t| t.fontes.pegar(Fonte::Dez)).unwrap_or_default();
            SendMessageW(hwnd, 0x0030, Some(WPARAM(fonte.0 as usize)), Some(LPARAM(1)));
            super::campo::aplicar_limite_e_margem(hwnd, *regra, e.escala());
            let _ = SetWindowTextW(hwnd, PCWSTR(largo(valor).as_ptr()));
            // Seleção inicial em unidades UTF-16, não bytes.
            let unidades = modo_foco_win::puro_ui::unidades_utf16(valor);
            let _ = SendMessageW(hwnd, EM_SETSEL as u32, Some(WPARAM(0)), Some(LPARAM(unidades as isize)));
        }
        e.edits.push(hwnd);
    }
    true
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
        // Botões medidos na fonte do estilo, com teto, quebrando
        // em fileiras: fileira única estourava o teto de 760.
        let larguras_botoes: Vec<i32> = e
            .spec
            .botoes
            .iter()
            .map(|b| {
                largura_botao_estilo(&mut tela, escala, &b.texto, b.estilo)
                    .min(px(escala, 700))
            })
            .collect();
        let largura_alvo = largura_texto.max(maior).min(px(escala, 724));
        let fileiras = modo_foco_win::puro_ui::quebrar_fileira(
            &larguras_botoes,
            largura_alvo,
            px(escala, 8),
        );
        for fileira in &fileiras {
            let soma: i32 = fileira.iter().map(|i| larguras_botoes[*i]).sum::<i32>()
                + px(escala, 8) * fileira.len().saturating_sub(1) as i32;
            maior = maior.max(soma);
        }
        let n_fileiras = fileiras.len().max(1) as i32;
        altura += px(escala, 10)
            + n_fileiras * px(escala, BOTAO_ALTURA)
            + (n_fileiras - 1) * px(escala, 8)
            + px(escala, 18);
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
            if let Some((y_inicio, rolagem_inicio, faixa, trilho)) = e.arrastando {
                e.rolagem = crate::exibicao::offset_arrastar_rolagem(
                    rolagem_inicio,
                    y - y_inicio,
                    faixa,
                    trilho,
                    faixa,
                );
                let _ = InvalidateRect(Some(hwnd), None, false);
                return LRESULT(0);
            }
            let novo = e.alvos.iter().find(|(_, _, r, clicavel)| *clicavel && contem(*r, x, y)).map(|(t, i, _, _)| (*t, *i));
            if novo != e.hover {
                e.hover = novo;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            if let Some(polegar) = e.ret_polegar {
                if contem(polegar, x, y) {
                    let faixa = crate::exibicao::rolagem_maxima(
                        e.altura_conteudo,
                        e.altura_visivel,
                    );
                    let trilho = (e.altura_visivel - altura_ret(polegar)).max(1);
                    e.arrastando = Some((y, e.rolagem, faixa, trilho));
                    SetCapture(hwnd);
                    return LRESULT(0);
                }
            }
            // Clique exige pressionar dentro: guarda o alvo e
            // captura; soltar fora nao ativa nada.
            e.pressionado = e
                .alvos
                .iter()
                .find(|(_, _, r, clicavel)| *clicavel && contem(*r, x, y))
                .map(|(t, i, _, _)| (*t, *i));
            if e.pressionado.is_some() {
                SetCapture(hwnd);
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            if e.arrastando.take().is_some() {
                let _ = ReleaseCapture();
                return LRESULT(0);
            }
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            let solto = e
                .alvos
                .iter()
                .find(|(_, _, r, clicavel)| *clicavel && contem(*r, x, y))
                .map(|(t, i, _, _)| (*t, *i));
            let pressionado = e.pressionado.take();
            if pressionado.is_some() {
                let _ = ReleaseCapture();
            }
            if modo_foco_win::puro_ui::clique_completa(
                pressionado.as_ref(),
                solto.as_ref(),
            ) {
                let (tipo, indice) = solto.unwrap();
                if let Some(posicao) =
                    e.ordem_foco.iter().position(|(t, i)| *t == tipo && *i == indice)
                {
                    e.foco = posicao;
                }
                avisar_foco_dialogo(e, tipo, indice);
                clicar(e, tipo, indice);
            }
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => {
            e.pressionado = None;
            e.arrastando = None;
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            // Nova escala: tela nova, fonte nova nos EDITs antes
            // de a antiga morrer, janela no retangulo sugerido
            // preso a area util.
            let dpi = (wparam.0 >> 16) as u32;
            let escala = (dpi as f32 / 96.0).max(0.5);
            let sugerido = *(lparam.0 as *const RECT);
            let area = super::combo::area_util_da_janela(hwnd);
            let largura = largura_ret(sugerido).min(largura_ret(area).max(1));
            let altura = altura_ret(sugerido).min(altura_ret(area).max(1));
            let x = crate::exibicao::posicao_na_area_util(sugerido.left, largura, area.left, largura_ret(area));
            let y = crate::exibicao::posicao_na_area_util(sugerido.top, altura, area.top, altura_ret(area));
            let _ = SetWindowPos(hwnd, None, x, y, largura, altura, SWP_NOZORDER | SWP_NOACTIVATE);
            let mut cliente = RECT::default();
            let _ = GetClientRect(hwnd, &mut cliente);
            let hdc = windows::Win32::Graphics::Gdi::GetDC(Some(hwnd));
            let tela_nova = Tela::nova(cliente.right.max(1), cliente.bottom.max(1), escala, hdc);
            windows::Win32::Graphics::Gdi::ReleaseDC(Some(hwnd), hdc);
            let fonte = tela_nova.fontes.pegar(Fonte::Dez);
            for edit in &e.edits {
                SendMessageW(*edit, 0x0030, Some(WPARAM(fonte.0 as usize)), Some(LPARAM(1)));
            }
            e.tela = Some(tela_nova);
            let _ = InvalidateRect(Some(hwnd), None, false);
            return LRESULT(0);
        }
        WM_GETOBJECT => {
            if lparam.0 == -4 {
                return super::acessivel::responder_get_object(hwnd, wparam, foto_acessivel_dialogo(e));
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = (wparam.0 >> 16) as i16 as i32;
            let (passos, resto) = crate::exibicao::acumular_roda(e.roda_resto, delta);
            e.roda_resto = resto;
            e.rolagem = crate::exibicao::limitar_rolagem(
                e.rolagem - passos * px(e.escala(), 48),
                e.altura_conteudo,
                e.altura_visivel,
            );
            let _ = InvalidateRect(Some(hwnd), None, false);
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
            // Segurar Enter/Espaço/Esc não confirma/alterna
            // repetido nem atravessa para a janela depois.
            if !modo_foco_win::puro_ui::acao_tecla_aceita(
                wparam.0 as usize,
                modo_foco_win::puro_ui::tecla_repetida(lparam.0),
            ) {
                return LRESULT(0);
            }
            match wparam.0 as usize {
                VK_ESCAPE => esc_ou_fechar(e),
                VK_RETURN => {
                    // Enter age no que tem foco: caixinha/combo
                    // alterna, botão focado conclui, campo confirma
                    // o nome. O foco nasce no Cancelar/caixinha
                    // obrigatória, então Enter ao abrir nunca exclui.
                    if let Some((t, i)) = e.ordem_foco.get(e.foco).copied() {
                        match t {
                            0 | 1 => clicar(e, t, i),
                            2 => concluir(e, i),
                            _ => concluir(e, e.spec.padrao),
                        }
                    } else {
                        esc_ou_fechar(e);
                    }
                }
                VK_TAB => {
                    let n = e.ordem_foco.len();
                    if n > 0 {
                        let shift = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(
                            super::janela::VK_SHIFT as i32,
                        ) < 0;
                        e.foco = if shift {
                            (e.foco + n - 1) % n
                        } else {
                            (e.foco + 1) % n
                        };
                        posicionar_foco(e);
                        if let Some((t, i)) = e.ordem_foco.get(e.foco).copied() {
                            avisar_foco_dialogo(e, t, i);
                        }
                    }
                }
                VK_SPACE => {
                    if let Some((t, i)) = e.ordem_foco.get(e.foco).copied() {
                        if t != 3 {
                            clicar(e, t, i);
                        }
                    }
                }
                VK_NEXT | VK_PRIOR | VK_HOME | VK_END => {
                    let pagina = e.altura_visivel.max(1);
                    let novo = match wparam.0 as usize {
                        VK_NEXT => e.rolagem + pagina,
                        VK_PRIOR => e.rolagem - pagina,
                        VK_HOME => 0,
                        _ => i32::MAX,
                    };
                    e.rolagem = crate::exibicao::limitar_rolagem(
                        novo,
                        e.altura_conteudo,
                        e.altura_visivel,
                    );
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            esc_ou_fechar(e);
            return LRESULT(0);
        }
        WM_COMBO_ESCOLHEU => {
            if lparam.0 < 0 {
                // Popup fechou sem escolher (Esc/clique fora): limpa
                // o estado e o diálogo volta a responder normalmente.
                e.combo_aberto = None;
                let _ = InvalidateRect(Some(hwnd), None, false);
                return LRESULT(0);
            }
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
                let r = e.alvos.iter().find(|(t, i, _, _)| *t == 1 && *i == indice).map(|(_, _, r, _)| *r).unwrap_or_default();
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
            e.foco = e.ordem_foco.iter().position(|(t, i)| *t == 1 && *i == indice).unwrap_or(e.foco);
            super::combo::abrir(e.hwnd, super::combo::AlvoCombo::Dialogo(indice), opcoes, selecionado, rect_tela, e.escala(), HFONT::default());
            // Depois de abrir: fechar um popup anterior avisa o
            // dono na hora e limparia este estado se fosse antes.
            e.combo_aberto = if super::combo::aberto() { Some(indice) } else { None };
        }
        2 => {
            let acao = e.spec.acoes.get(indice).copied().unwrap_or(AcaoBotao::Fechar);
            match acao {
                AcaoBotao::Fechar => concluir(e, indice),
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

/// Esc/X: cancelar, ou fechar sem escolha quando não há botão de
/// cancelar. Nunca o botão principal.
fn esc_ou_fechar(e: &mut Estado) {
    if e.combo_aberto.is_some() && !super::combo::aberto() {
        // Estado velho sem popup de verdade não trava o diálogo.
        e.combo_aberto = None;
    }
    match crate::exibicao::botao_esc_dialogo(e.spec.cancelar) {
        Some(botao) => concluir(e, botao),
        None => {
            e.encerrado = true;
            unsafe {
                let _ = DestroyWindow(e.hwnd);
            }
        }
    }
}

fn concluir(e: &mut Estado, botao: usize) {
    if e.combo_aberto.is_some() {
        if super::combo::aberto() {
            return;
        }
        e.combo_aberto = None;
    }
    if botao == e.spec.padrao {
        // Caixinhas obrigatórias independentes: falta uma, não
        // conclui, e o foco volta para a primeira que falta.
        let faltando = e
            .spec
            .caixas_obrigatorias
            .iter()
            .copied()
            .find(|i| !e.caixas.get(*i).copied().unwrap_or(false));
        if let Some(indice) = faltando {
            let texto = e
                .spec
                .linhas
                .iter()
                .filter_map(|l| match l {
                    Linha::Caixa { texto, .. } => Some(texto.clone()),
                    _ => None,
                })
                .nth(indice)
                .unwrap_or_default();
            e.erro = Some(format!("Marque \u{201c}{texto}\u{201d} para continuar."));
            if let Some(posicao) = e.ordem_foco.iter().position(|(t, i)| *t == 0 && *i == indice) {
                e.foco = posicao;
            }
            unsafe {
                let _ = InvalidateRect(Some(e.hwnd), None, false);
            }
            return;
        }
    }
    if e.spec.exigir_marcado && botao == e.spec.padrao {
        let n = e.caixas.len().saturating_sub(1);
        if !e.caixas.iter().take(n).any(|c| *c) {
            e.erro = Some("Selecione pelo menos um perfil para exportar.".to_string());
            unsafe {
                let _ = InvalidateRect(Some(e.hwnd), None, false);
            }
            return;
        }
    }
    let campos: Vec<String> = e.edits.iter().map(|h| super::campo::ler_texto(*h)).collect();
    e.resultado = Some(Resultado {
        botao,
        campos,
        combos: e.combos.clone(),
    });
    e.encerrado = true;
    unsafe {
        let _ = DestroyWindow(e.hwnd);
    }
}

fn posicionar_foco(e: &mut Estado) {
    // Foco de teclado rola a faixa até o alvo aparecer.
    if let Some((t, i)) = e.ordem_foco.get(e.foco).copied() {
        if t != 2 {
            if let Some((_, _, r, _)) = e.alvos.iter().find(|(tt, ii, _, _)| *tt == t && *ii == i) {
                let r = *r;
                if r.top < e.faixa.top {
                    e.rolagem -= e.faixa.top - r.top;
                } else if r.bottom > e.faixa.bottom {
                    e.rolagem += r.bottom - e.faixa.bottom;
                }
                e.rolagem = crate::exibicao::limitar_rolagem(
                    e.rolagem,
                    e.altura_conteudo,
                    e.altura_visivel,
                );
            }
        }
    }
    unsafe {
        let _ = InvalidateRect(Some(e.hwnd), None, false);
        if let Some((t, i)) = e.ordem_foco.get(e.foco) {
            if *t == 3 {
                if let Some(hwnd) = e.edits.get(*i) {
                    let _ = SetFocus(Some(*hwnd));
                }
            } else {
                let _ = SetFocus(Some(e.hwnd));
            }
        }
    }
}

/// Child-id acessível do alvo (ordem dos alvos desenhados).
fn filho_dialogo(e: &Estado, tipo: u8, indice: usize) -> i32 {
    e.alvos
        .iter()
        .filter(|(t, _, _, _)| *t != 3)
        .position(|(t, i, _, _)| *t == tipo && *i == indice)
        .map(|p| p as i32 + 1)
        .unwrap_or(0)
}

fn avisar_foco_dialogo(e: &Estado, tipo: u8, indice: usize) {
    let filho = filho_dialogo(e, tipo, indice);
    if filho > 0 {
        super::acessivel::avisar_foco(e.hwnd, filho);
    }
}

/// Foto acessível do diálogo: caixinhas/combos/botões desenhados
/// (EDIT nativo já é acessível sozinho).
fn foto_acessivel_dialogo(e: &Estado) -> super::acessivel::FotoAcessivel {
    use super::acessivel::*;
    let mut origem = POINT::default();
    unsafe {
        let _ = ClientToScreen(e.hwnd, &mut origem);
    }
    let mut filhos = Vec::new();
    let (mut i_caixa, mut i_combo) = (0usize, 0usize);
    // Nomes na ordem das linhas, casando com a ordem dos alvos.
    let mut nomes: Vec<(u8, usize, String, u32, u32)> = Vec::new();
    for linha in &e.spec.linhas {
        match linha {
            Linha::Caixa { texto, .. } => {
                let marcado = e.caixas.get(i_caixa).copied().unwrap_or(false);
                nomes.push((
                    0,
                    i_caixa,
                    texto.clone(),
                    PAPEL_CAIXINHA,
                    ESTADO_FOCAVEL | if marcado { ESTADO_MARCADO } else { 0 },
                ));
                i_caixa += 1;
            }
            Linha::Combo { rotulo, opcoes, .. } => {
                let atual = e
                    .combos
                    .get(i_combo)
                    .and_then(|s| opcoes.get(*s))
                    .cloned()
                    .unwrap_or_default();
                nomes.push((
                    1,
                    i_combo,
                    format!("{rotulo}: {atual}"),
                    PAPEL_COMBO,
                    ESTADO_FOCAVEL,
                ));
                i_combo += 1;
            }
            _ => {}
        }
    }
    for (i, b) in e.spec.botoes.iter().enumerate() {
        nomes.push((2, i, b.texto.clone(), PAPEL_BOTAO, ESTADO_FOCAVEL));
    }
    for (tipo, indice, r, _) in e.alvos.iter().filter(|(t, _, _, _)| *t != 3) {
        let Some((_, _, nome, papel, estado)) = nomes
            .iter()
            .find(|(t, i, _, _, _)| t == tipo && i == indice)
        else {
            continue;
        };
        filhos.push(FilhoAcessivel {
            nome: nome.clone(),
            papel: *papel,
            estado: *estado,
            ret: deslocar(*r, origem.x, origem.y),
            focado: e.ordem_foco.get(e.foco) == Some(&(*tipo, *indice)),
        });
    }
    super::acessivel::FotoAcessivel {
        nome: e.spec.titulo.clone(),
        filhos,
    }
}

/// Altura de uma linha com o respiro de baixo, medida na fonte real.
fn altura_linha_dlg(tela: &mut Tela, escala: f32, largura_texto: i32, linha: &Linha) -> i32 {
    match linha {
        Linha::Titulo(_) => tela.altura_linha(Fonte::Titulo) + px(escala, 6),
        Linha::Paragrafo(t) | Linha::Nota(t) => {
            tela.altura_quebra(Fonte::Dez, t, largura_texto) + px(escala, 8)
        }
        Linha::Lista(itens) => {
            itens
                .iter()
                .map(|item| {
                    tela.altura_quebra(Fonte::Dez, item, largura_texto - px(escala, 16))
                        + px(escala, 2)
                })
                .sum::<i32>()
                + px(escala, 8)
        }
        Linha::Campo { .. } => {
            tela.altura_linha(Fonte::Dez) + px(escala, 6) + px(escala, CAMPO_ALTURA) + px(escala, 8)
        }
        Linha::Caixa { texto, .. } => {
            tela.altura_quebra(Fonte::Dez, texto, largura_texto - px(escala, 24))
                .max(px(escala, CAIXINHA))
                + px(escala, 8)
        }
        Linha::Combo { .. } => px(escala, COMBO_ALTURA) + px(escala, 8),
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
    let largura_texto = (tela.largura - respiro * 2).max(1);
    let alturas: Vec<i32> = e
        .spec
        .linhas
        .iter()
        .map(|linha| altura_linha_dlg(tela, escala, largura_texto, linha))
        .collect();
    // Todas as linhas rolam juntas na faixa (texto, campo,
    // caixinhas e combos na ordem); erro com teto e botões em
    // fileiras ficam sempre visíveis embaixo.
    let altura_conteudo: i32 = alturas.iter().sum();
    let larguras_botoes: Vec<i32> = e
        .spec
        .botoes
        .iter()
        .map(|b| {
            largura_botao_estilo(tela, escala, &b.texto, b.estilo).min(largura_texto)
        })
        .collect();
    let fileiras = modo_foco_win::puro_ui::quebrar_fileira(
        &larguras_botoes,
        largura_texto,
        px(escala, 8),
    );
    let n_fileiras = fileiras.len().max(1) as i32;
    let altura_botoes = px(escala, 10)
        + n_fileiras * px(escala, BOTAO_ALTURA)
        + (n_fileiras - 1) * px(escala, 8);
    let altura_erro = e
        .erro
        .as_ref()
        .map(|erro| {
            modo_foco_win::puro_ui::altura_erro_limitada(
                tela.altura_quebra(Fonte::Dez, erro, largura_texto),
                tela.altura_linha(Fonte::Dez),
                3,
            ) + px(escala, 8)
        })
        .unwrap_or(0);
    let altura_visivel =
        (tela.altura - respiro * 2 - altura_erro - altura_botoes).max(0);
    e.altura_conteudo = altura_conteudo;
    e.altura_visivel = altura_visivel;
    e.rolagem = crate::exibicao::limitar_rolagem(e.rolagem, altura_conteudo, altura_visivel);
    let faixa = retangulo(0, respiro, tela.largura, altura_visivel);
    e.faixa = faixa;
    unsafe {
        let _ = SaveDC(tela.hdc);
    }
    tela.recortar(faixa);
    let mut y = respiro - e.rolagem;
    let (mut i_caixa, mut i_combo, mut i_campo) = (0usize, 0usize, 0usize);
    for (linha, altura) in e.spec.linhas.iter().zip(&alturas) {
        let visivel = y + *altura >= faixa.top && y <= faixa.bottom;
        match linha {
            Linha::Titulo(t) => {
                if visivel {
                    let altura_titulo = tela.altura_linha(Fonte::Titulo);
                    tela.texto_limitado(
                        Fonte::Titulo,
                        t,
                        retangulo(respiro, y, largura_texto, altura_titulo),
                        if e.spec.titulo_vermelho {
                            COR_VERMELHO_HOVER
                        } else {
                            COR_AZUL_CLARO
                        },
                        false,
                    );
                }
            }
            Linha::Paragrafo(t) => {
                if visivel {
                    tela.texto_quebra(
                        Fonte::Dez,
                        t,
                        retangulo(respiro, y, largura_texto, altura - px(escala, 8)),
                        COR_TEXTO,
                    );
                }
            }
            Linha::Nota(t) => {
                if visivel {
                    tela.texto_quebra(
                        Fonte::Dez,
                        t,
                        retangulo(respiro, y, largura_texto, altura - px(escala, 8)),
                        COR_TEXTO_APAGADO,
                    );
                }
            }
            Linha::Lista(itens) => {
                if visivel {
                    let mut yi = y;
                    for item in itens {
                        let h = tela.altura_quebra(
                            Fonte::Dez,
                            item,
                            largura_texto - px(escala, 16),
                        );
                        tela.texto_quebra(
                            Fonte::Dez,
                            item,
                            retangulo(
                                respiro + px(escala, 16),
                                yi,
                                largura_texto - px(escala, 16),
                                h,
                            ),
                            COR_TEXTO,
                        );
                        yi += h + px(escala, 2);
                    }
                }
            }
            Linha::Campo { rotulo, .. } => {
                let topo_campo = y + tela.altura_linha(Fonte::Dez) + px(escala, 6);
                let r = retangulo(respiro, topo_campo, largura_texto, px(escala, CAMPO_ALTURA));
                if visivel {
                    let altura_rotulo = tela.altura_linha(Fonte::Dez);
                    tela.texto_limitado(
                        Fonte::Dez,
                        rotulo,
                        retangulo(respiro, y, largura_texto, altura_rotulo),
                        COR_TEXTO,
                        false,
                    );
                    let em_foco = unsafe {
                        windows::Win32::UI::Input::KeyboardAndMouse::GetFocus()
                    } == e.edits.get(i_campo).copied().unwrap_or_default();
                    tela.arredondado(r, COR_SUPERFICIE, px(escala, RAIO));
                    tela.contorno(
                        r,
                        if em_foco { COR_AZUL_CLARO } else { COR_BORDA_FORTE },
                        px(escala, RAIO),
                    );
                }
                // EDIT preso a faixa: recortado na borda ou
                // escondido fora dela, nunca sobre erro/botoes.
                if let Some(hwnd) = e.edits.get(i_campo).copied() {
                    unsafe {
                        let topo = r.top.max(faixa.top);
                        let fundo = r.bottom.min(faixa.bottom);
                        if fundo > topo {
                            let _ = SetWindowPos(
                                hwnd,
                                None,
                                r.left + px(escala, 8),
                                topo + 1,
                                largura_ret(r) - px(escala, 16),
                                (fundo - topo - 2).max(1),
                                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                            );
                        } else {
                            let _ = ShowWindow(
                                hwnd,
                                windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
                            );
                        }
                    }
                }
                e.alvos.push((3, i_campo, r, visivel));
                e.ordem_foco.push((3, i_campo));
                i_campo += 1;
            }
            Linha::Caixa { texto, .. } => {
                let h = altura - px(escala, 8);
                let r = retangulo(respiro, y, largura_texto, h);
                if visivel {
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
                            foco: e.ordem_foco.len() == e.foco,
                            habilitado: true,
                            ..Default::default()
                        },
                    );
                }
                let clicavel = modo_foco_win::puro_ui::retangulo_visivel(
                    (r.left, r.top, r.right, r.bottom),
                    (faixa.left, faixa.top, faixa.right, faixa.bottom),
                ) && r.top >= faixa.top
                    && r.bottom <= faixa.bottom;
                e.alvos.push((0, i_caixa, r, clicavel));
                e.ordem_foco.push((0, i_caixa));
                i_caixa += 1;
            }
            Linha::Combo { rotulo, opcoes, .. } => {
                let w_rotulo = tela.medir(Fonte::Dez, rotulo).cx.min(largura_texto / 2);
                let mut w = 0;
                for o in opcoes {
                    w = w.max(tela.medir(Fonte::Dez, o).cx + px(escala, COMBO_SETA + 16));
                }
                let r = retangulo(
                    respiro + w_rotulo + px(escala, 8),
                    y,
                    w.min(largura_texto - w_rotulo - px(escala, 8)).max(1),
                    px(escala, COMBO_ALTURA),
                );
                if visivel {
                    tela.texto_limitado(
                        Fonte::Dez,
                        rotulo,
                        RECT {
                            left: respiro,
                            top: y,
                            right: respiro + w_rotulo,
                            bottom: y + px(escala, COMBO_ALTURA),
                        },
                        COR_TEXTO,
                        false,
                    );
                    desenhar_combo(
                        tela,
                        escala,
                        r,
                        opcoes.get(e.combos[i_combo]).map(|s| s.as_str()).unwrap_or(""),
                        EstadoVisual {
                            hover: e.hover == Some((1, i_combo)),
                            foco: e.ordem_foco.len() == e.foco,
                            habilitado: true,
                            ..Default::default()
                        },
                        e.combo_aberto == Some(i_combo),
                    );
                }
                let clicavel = r.top >= faixa.top && r.bottom <= faixa.bottom;
                e.alvos.push((1, i_combo, r, clicavel));
                e.ordem_foco.push((1, i_combo));
                i_combo += 1;
            }
        }
        y += altura;
    }
    unsafe {
        let _ = RestoreDC(tela.hdc, -1);
        SelectClipRgn(tela.hdc, None);
    }
    tela.fonte_atual = None;
    e.ret_polegar = desenhar_barra_rolagem(
        tela,
        escala,
        faixa,
        altura_conteudo,
        e.rolagem,
        e.arrastando.is_some(),
    );
    // Erro com teto de linhas, recortado, acima dos botões.
    let mut y = faixa.bottom;
    if let Some(erro) = &e.erro {
        let h = altura_erro - px(escala, 8);
        tela.recortar(retangulo(respiro, y, largura_texto, h.max(0)));
        tela.texto_quebra(
            Fonte::Dez,
            erro,
            retangulo(respiro, y, largura_texto, h.max(0)),
            COR_ERRO,
        );
        unsafe {
            SelectClipRgn(tela.hdc, None);
        }
        tela.fonte_atual = None;
        y += altura_erro;
    }
    y += px(escala, 10);
    for (linha_botoes, fileira) in fileiras.iter().enumerate() {
        let y_botao = y + linha_botoes as i32 * (px(escala, BOTAO_ALTURA) + px(escala, 8));
        let mut x = respiro;
        for &i in fileira {
            let b = &e.spec.botoes[i];
            let w = larguras_botoes[i];
            let r = retangulo(x, y_botao, w, px(escala, BOTAO_ALTURA));
            desenhar_botao(
                tela,
                escala,
                r,
                &b.texto,
                b.estilo,
                EstadoVisual {
                    hover: e.hover == Some((2, i)),
                    foco: e.ordem_foco.len() == e.foco,
                    habilitado: true,
                    ..Default::default()
                },
            );
            e.alvos.push((2, i, r, true));
            e.ordem_foco.push((2, i));
            x += w + px(escala, 8);
        }
    }
    if e.foco >= e.ordem_foco.len() {
        e.foco = e.ordem_foco.len().saturating_sub(1);
    }
    tela.apresentar(hdc);
}

// ---- seletores de arquivo/pasta -----------------------------------------

pub(crate) fn dialogo_abrir_arquivo(dono: HWND) -> Option<PathBuf> {
    // Buffer de caminho longo: caminho >1023 nao vira cancelamento.
    let mut caminho = vec![0u16; 32768];
    let filtro = largo("Perfil do Modo Foco (*.json)\0*.json\0Todos os arquivos\0*.*\0");
    let titulo = largo("Importar perfis");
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
    let fim = caminho.iter().position(|u| *u == 0).unwrap_or(caminho.len());
    let caminho_texto = String::from_utf16_lossy(&caminho[..fim]);
    (!caminho_texto.is_empty()).then(|| PathBuf::from(caminho_texto))
}

pub(crate) fn dialogo_salvar_arquivo(dono: HWND, titulo: &str, nome_inicial: &str) -> Option<PathBuf> {
    let mut caminho = vec![0u16; 32768];
    // Nome inicial truncado sem partir emoji; nunca panica.
    let nome = modo_foco_win::puro_ui::truncar_nome_arquivo(nome_inicial, 255);
    let padrao = largo_sem_zero(&nome);
    let n = padrao.len().min(caminho.len() - 1);
    caminho[..n].copy_from_slice(&padrao[..n]);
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
    let fim = caminho.iter().position(|u| *u == 0).unwrap_or(caminho.len());
    let caminho_texto = String::from_utf16_lossy(&caminho[..fim]);
    (!caminho_texto.is_empty()).then(|| PathBuf::from(caminho_texto))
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

/// "Novo perfil": nome + Criar (Esc/X cancela), como no Python.
pub(crate) fn pedir_nome(dono: HWND, titulo: &str, rotulo: &str, com_cancelar: bool) -> Option<String> {
    pedir_nome_valor(dono, titulo, rotulo, "", "Criar", com_cancelar)
}

/// Pedir nome já preenchido (renomear perfil/pasta, nomear pasta).
/// Cancelar sempre existe: sem ele, Esc/X criava o perfil em vez
/// de desistir. `com_cancelar` fica só por compatibilidade.
pub(crate) fn pedir_nome_valor(dono: HWND, titulo: &str, rotulo: &str, valor: &str, botao: &str, _com_cancelar: bool) -> Option<String> {
    let botoes = vec![
        BotaoDlg::novo(botao, EstiloBotao::Primario),
        BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
    ];
    let botoes_n = 2;
    let resultado = abrir(
        dono,
        Spec {
            titulo: titulo.to_string(),
            linhas: vec![Linha::Campo {
                rotulo: rotulo.to_string(),
                valor: valor.to_string(),
                regra: Some(TipoCaixa::NomeLivre),
            }],
            botoes,
            padrao: 0,
            cancelar: Some(1),
            largura: 320,
            titulo_vermelho: false,
            sincronizar_oferta: false,
            ligadas: Vec::new(),
            exigir_marcado: false,
            caixas_obrigatorias: Vec::new(),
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
            titulo: titulo.to_string(),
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
            caixas_obrigatorias: Vec::new(),
            acoes: vec![AcaoBotao::Fechar; 2],
        },
    )
    .map(|r| r.botao == 0)
    .unwrap_or(false)
}

/// Confirmação com os dois botões nomeados pela ação (nunca
/// Sim/Não): título é o assunto, Esc/X cancela.
pub(crate) fn confirmar_botoes(
    dono: HWND,
    titulo: &str,
    texto: &str,
    botao: &str,
    cancelar: &str,
) -> bool {
    abrir(
        dono,
        Spec {
            titulo: titulo.to_string(),
            linhas: vec![Linha::Paragrafo(texto.to_string())],
            botoes: vec![
                BotaoDlg::novo(botao, EstiloBotao::Primario),
                BotaoDlg::novo(cancelar, EstiloBotao::Secundario),
            ],
            padrao: 1,
            cancelar: Some(1),
            largura: 440,
            titulo_vermelho: false,
            sincronizar_oferta: false,
            ligadas: Vec::new(),
            exigir_marcado: false,
            caixas_obrigatorias: Vec::new(),
            acoes: vec![AcaoBotao::Fechar; 2],
        },
    )
    .map(|r| r.botao == 0)
    .unwrap_or(false)
}

/// Confirmação de ativação: lista comum, seção de aviso forte
/// e seção de desconhecidos marcados, cada uma com a sua
/// caixinha obrigatória (uma vez por ativação; Esc cancela).
/// Sem caixinha marcada, Ativar foco não conclui.
pub(crate) fn confirmar_ativacao(
    dono: HWND,
    confirmacao: &crate::ponte::ConfirmacaoAtivacao,
) -> bool {
    use crate::ponte::{
        NOTA_CONFIRMACAO, TEXTO_DESCONHECIDOS, TITULO_AVISO_FORTE, TITULO_DESCONHECIDOS,
    };
    let mut linhas = vec![Linha::Titulo("Fechar estes aplicativos?".to_string())];
    if !confirmacao.comuns.is_empty() {
        linhas.push(Linha::Lista(confirmacao.linhas_comuns()));
    }
    // Caixinhas obrigatórias vêm da regra pura da ponte, na
    // ordem das seções: aviso forte primeiro, desconhecidos
    // depois, independentes.
    let caixinhas = confirmacao.caixinhas_obrigatorias();
    let mut obrigatorias: Vec<usize> = Vec::new();
    let mut indice_caixa = 0usize;
    let mut proxima_caixinha = |linhas: &mut Vec<Linha>| {
        if let Some(texto) = caixinhas.get(obrigatorias.len()) {
            linhas.push(Linha::Caixa {
                texto: texto.to_string(),
                marcado: false,
            });
            obrigatorias.push(indice_caixa);
            indice_caixa += 1;
        }
    };
    if !confirmacao.avisos.is_empty() {
        linhas.push(Linha::Paragrafo(TITULO_AVISO_FORTE.to_string()));
        linhas.push(Linha::Lista(confirmacao.linhas_avisos()));
        proxima_caixinha(&mut linhas);
    }
    if !confirmacao.desconhecidos.is_empty() {
        linhas.push(Linha::Paragrafo(TITULO_DESCONHECIDOS.to_string()));
        linhas.push(Linha::Lista(confirmacao.linhas_desconhecidos()));
        linhas.push(Linha::Paragrafo(TEXTO_DESCONHECIDOS.to_string()));
        proxima_caixinha(&mut linhas);
    }
    for nota in &confirmacao.notas {
        linhas.push(Linha::Nota(nota.clone()));
    }
    linhas.push(Linha::Nota(NOTA_CONFIRMACAO.to_string()));
    abrir(
        dono,
        Spec {
            titulo: "Ativar foco".to_string(),
            linhas,
            botoes: vec![
                BotaoDlg::novo("Ativar foco", EstiloBotao::Primario),
                BotaoDlg::novo("Cancelar", EstiloBotao::Secundario),
            ],
            padrao: 0,
            cancelar: Some(1),
            largura: 480,
            titulo_vermelho: false,
            sincronizar_oferta: false,
            ligadas: Vec::new(),
            exigir_marcado: false,
            caixas_obrigatorias: obrigatorias,
            acoes: vec![AcaoBotao::Fechar; 2],
        },
    )
    .map(|r| r.botao == 0)
    .unwrap_or(false)
}
