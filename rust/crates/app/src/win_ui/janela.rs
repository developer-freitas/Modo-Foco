//! Janela principal: classe, laço de mensagens, desenho do cabeçalho,
//! abas e páginas; mouse, teclado e rolagem; timer do controlador
//! (bandeira, atalho, atualização, assistente, ofertas, listas).

use super::*;
use std::collections::HashMap;

use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, SW_RESTORE, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW};

/// Cartão dentro da janela: um de cada vez (assistente ou atalho).
pub(crate) enum Cartao {
    Assistente {
        itens: Vec<&'static EtapaAssistente>,
        indice: usize,
    },
    Atalho,
}

/// Estado só da interface (não vai para arquivo): o que a pessoa abriu,
/// onde está o mouse, o que tem foco de teclado, textos digitados.
pub(crate) struct UiEstado {
    pub explicacoes_abertas: BTreeSet<u16>,
    pub filhos_abertos: BTreeSet<String>,
    pub hover: Option<Id>,
    pub pressionado: Option<Id>,
    pub foco: Option<Id>,
    pub combo_aberto: Option<Id>,
    pub intervalo_personalizado: bool,
    pub ram_personalizado: bool,
    pub vinculo_perfil: String,
    pub prioridade_marcados: BTreeMap<String, bool>,
    pub prioridade_niveis: BTreeMap<String, String>,
    pub mouse: POINT,
}

pub(crate) struct Janela {
    pub(crate) hwnd: HWND,
    pub(crate) ponte: EstadoPonte,
    pub(crate) ui: UiEstado,
    pub(crate) tela: Option<Tela>,
    pub(crate) escala: f32,
    pub(crate) icone: Option<HICON>,
    pub(crate) layout: Option<Layout>,
    pub(crate) layout_sujo: bool,
    pub(crate) aba: usize,
    /// Deslocamentos por região (sobrevivem ao redesenho da página).
    pub(crate) offsets: HashMap<RegiaoId, i32>,
    pub(crate) edits: HashMap<CampoId, HWND>,
    pub(crate) campos_texto: HashMap<CampoId, String>,
    pub(crate) foto: Option<crate::ponte::FotoLista>,
    pub(crate) prioridade: Vec<super::paginas::LinhaPrioridade>,
    pub(crate) ram: Option<modo_foco_win::RamStatus>,
    pub(crate) cpu_linhas: Vec<String>,
    pub(crate) valvula_registro: Vec<String>,
    pub(crate) assinatura_lista: String,
    pub(crate) assinatura_prioridade: String,
    pub(crate) bandeja: Option<Bandeja>,
    pub(crate) _atalho: Option<AtalhoGlobal>,
    pub(crate) eventos_bandeja: Vec<Receiver<EventoBandeja>>,
    pub(crate) atualizacao_rx: Option<Receiver<Option<AtualizacaoDisponivel>>>,
    pub(crate) atualizacao_disponivel: Option<AtualizacaoDisponivel>,
    pub(crate) atualizacao_abertura: bool,
    pub(crate) ultima_conferencia: f64,
    pub(crate) foco_na_bandeja: bool,
    pub(crate) cartao: Option<Cartao>,
    pub(crate) assistente_concluido: bool,
    pub(crate) atalho_respondido: bool,
    pub(crate) copias_respondidas: bool,
    pub(crate) copias_cache: Option<Vec<String>>,
    pub(crate) oferta: Option<Oferta>,
    /// Quantos modais (dialogo proprio/caixa nativa) estao abertos.
    /// Contagem, nao booleano: modal dentro de modal nao desliga a guarda.
    pub(crate) modais_abertos: usize,
    /// Pintura em andamento: despertar nao refaz layout por dentro dela.
    pub(crate) em_desenho: bool,
    /// Layout em andamento: notificacao sincrona de campo nao reentra.
    pub(crate) em_layout: bool,
    pub(crate) arrastando_rolagem: Option<(RegiaoId, i32, i32)>,
    pub(crate) ticks: u64,
    /// Guarda anti-reentrada: modal (MessageBox/dialogo) despacha
    /// WM_TIMER com o tick externo ainda na pilha; o aninhado retorna.
    pub(crate) em_tick: bool,
    /// Ultimo retangulo/visibilidade aplicado a cada caixa de texto,
    /// para nao chamar SetWindowPos a toa dentro da pintura.
    pub(crate) campos_posicionados: HashMap<CampoId, (RECT, bool)>,
    pub(crate) sair: bool,
    /// Ativando agora (fechamento educado em andamento): botão esperando.
    pub(crate) ativando: bool,
    /// Fechamento educado rodando fora da janela; conclusao no tick.
    pub(crate) ativacao_rx: Option<Receiver<(crate::ponte::PlanoAtivacao, Vec<String>)>>,
    /// Larguras das abas medidas (para o clique e o foco de teclado).
    pub(crate) abas_ret: Vec<RECT>,
    pub(crate) topo_pagina: i32,
    pub(crate) cartao_ret: Option<RECT>,
    pub(crate) cartao_botoes: Vec<(Id, RECT)>,
}

static mut JANELA_PTR: *mut Janela = std::ptr::null_mut();

#[allow(static_mut_refs)]
pub(crate) fn janela() -> Option<&'static mut Janela> {
    unsafe {
        if JANELA_PTR.is_null() {
            None
        } else {
            Some(&mut *JANELA_PTR)
        }
    }
}

/// Mensagem interna: o popup de escolha devolveu um índice.
pub(crate) const WM_COMBO_ESCOLHEU: u32 = 0x8002;

pub(crate) fn executar() -> Result<(), String> {
    unsafe {
        // DPI por monitor: a janela mede e desenha na escala real em
        // 100/125/150/200%, sem borrão e sem corte.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let ponte = EstadoPonte::carregar();
    let caminho_icone = ponte.pasta_dados.join("modo_foco.ico");
    if std::fs::read(&caminho_icone)
        .map(|b| b != ICONE_BYTES)
        .unwrap_or(true)
    {
        let _ = std::fs::write(&caminho_icone, ICONE_BYTES);
    }
    let foco_ativo = ponte.foco_ativo;
    let instancia: HINSTANCE = unsafe { GetModuleHandleW(None).unwrap_or_default() }.into();
    let classe = largo("ModoFocoJanela");
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
    let icone = carregar_icone_recurso(instancia);
    let classe_janela = WNDCLASSW {
        style: Default::default(),
        lpfnWndProc: Some(procedimento),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instancia,
        hIcon: icone.unwrap_or_default(),
        hCursor: cursor,
        // Fundo proprio da cor do tema: a janela nunca nasce branca,
        // mesmo se a primeira pintura falhar (o Tk do Python idem).
        hbrBackground: unsafe { CreateSolidBrush(COLORREF(COR_FUNDO)) },
        lpszMenuName: PCWSTR::null(),
        lpszClassName: pcwstr(&classe),
    };
    unsafe {
        RegisterClassW(&classe_janela);
    }
    let titulo = largo(&format!("Modo Foco v{VERSAO}"));
    let escala_inicial = 1.0;
    let (largura, altura) = (
        px(escala_inicial, JANELA_LARGURA) + px(escala_inicial, 16),
        px(escala_inicial, JANELA_ALTURA) + px(escala_inicial, 39),
    );
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            pcwstr(&classe),
            pcwstr(&titulo),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            0x8000_0000u32 as i32 /* CW_USEDEFAULT */,
            0,
            largura,
            altura,
            None,
            None,
            Some(instancia),
            None,
        )
        .map_err(|_| "Não consegui abrir a janela do Modo Foco.".to_string())?
    };
    // Barra de título escura quando o Windows permite (Win10 1809+/Win11).
    unsafe {
        let escuro: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const i32 as *const _, 4);
    }
    let mut janela = Janela {
        hwnd,
        ponte,
        ui: UiEstado {
            explicacoes_abertas: BTreeSet::new(),
            filhos_abertos: BTreeSet::new(),
            hover: None,
            pressionado: None,
            foco: None,
            combo_aberto: None,
            intervalo_personalizado: false,
            ram_personalizado: false,
            vinculo_perfil: String::new(),
            prioridade_marcados: BTreeMap::new(),
            prioridade_niveis: BTreeMap::new(),
            mouse: POINT::default(),
        },
        tela: None,
        escala: 1.0,
        icone,
        layout: None,
        layout_sujo: true,
        aba: 0,
        offsets: HashMap::new(),
        edits: HashMap::new(),
        campos_texto: HashMap::new(),
        foto: None,
        prioridade: Vec::new(),
        ram: None,
        cpu_linhas: Vec::new(),
        valvula_registro: Vec::new(),
        assinatura_lista: String::new(),
        assinatura_prioridade: String::new(),
        bandeja: None,
        _atalho: None,
        eventos_bandeja: Vec::new(),
        atualizacao_rx: None,
        atualizacao_disponivel: None,
        atualizacao_abertura: false,
        ultima_conferencia: 0.0,
        foco_na_bandeja: foco_ativo,
        cartao: None,
        assistente_concluido: false,
        atalho_respondido: false,
        copias_respondidas: false,
        copias_cache: None,
        oferta: None,
        modais_abertos: 0,
        em_desenho: false,
        em_layout: false,
        arrastando_rolagem: None,
        ticks: 0,
        em_tick: false,
        campos_posicionados: HashMap::new(),
        sair: false,
        ativando: false,
        ativacao_rx: None,
        abas_ret: Vec::new(),
        topo_pagina: 0,
        cartao_ret: None,
        cartao_botoes: Vec::new(),
    };
    janela.vinculo_perfil_padrao();
    unsafe {
        JANELA_PTR = &mut janela;
    }
    diagnostico("janela criada", &format!("{}x{}", largura, altura));
    // O WM_SIZE que o CreateWindow manda chega antes de JANELA_PTR existir e
    // é descartado: sem isto a tela (buffer) nunca nasce e a janela fica branca.
    janela.redimensionar();
    diagnostico("tela", if janela.tela.is_some() { "criada" } else { "NAO criada" });
    // Bandeja + Ctrl+Alt+F, reusando a crate win.
    if let Some((bandeja, rx)) = Bandeja::criar(Some(&caminho_icone), foco_ativo) {
        janela.bandeja = Some(bandeja);
        janela.eventos_bandeja.push(rx);
    }
    if let Some((atalho, rx)) = AtalhoGlobal::criar() {
        janela._atalho = Some(atalho);
        janela.eventos_bandeja.push(rx);
    }
    diagnostico("abertura", "bandeja e atalho prontos");
    janela.criar_campos();
    diagnostico("abertura", "campos criados");
    janela.atualizar_listas();
    diagnostico("abertura", "listas lidas");
    janela.atualizar_ram();
    janela.atualizar_cpu();
    // Layout e campos posicionados ANTES de mostrar: a primeira pintura
    // so pinta, nao monta pagina nem reposiciona controle por dentro.
    janela.layout_sujo = true;
    janela.relayout();
    diagnostico("abertura", "layout pronto");
    janela.conferir_atualizacao(true);
    diagnostico("abertura", "mostrando a janela");
    unsafe {
        let _ = SetTimer(Some(hwnd), TIMER_PRINCIPAL, 250, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    // Laço de mensagens.
    let mut msg = MSG::default();
    unsafe {
        loop {
            // GetMessageW devolve -1 em erro (não é "fim"): registra e segue.
            let r = GetMessageW(&mut msg, None, 0, 0).0;
            if r == -1 {
                // Erro: msg nao tem conteudo valido; nunca redespachar.
                let erro = windows::core::Error::from_win32();
                diagnostico("GetMessageW erro", &format!("{} ({:?})", erro.code(), erro.message()));
                break;
            }
            if r == 0 {
                diagnostico("fim do laco", "WM_QUIT recebida");
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if JANELA_PTR.is_null() {
                diagnostico("fim do laco", "janela destruida");
                break;
            }
        }
    }
    Ok(())
}

/// Ícone embutido no executável (recurso 1) ou, sem recurso, o arquivo
/// da pasta de dados — o mesmo ícone do Python.
pub(crate) fn carregar_icone_recurso(instancia: HINSTANCE) -> Option<HICON> {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::LoadIconW;
        if let Ok(icone) = LoadIconW(Some(instancia), PCWSTR(1usize as *const u16)) {
            if !icone.is_invalid() {
                return Some(icone);
            }
        }
        None
    }
}

#[allow(static_mut_refs)]
unsafe extern "system" fn procedimento(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(j) = janela() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_CREATE => {}
        WM_SIZE => {
            // SIZE_RESTORED (0) e SIZE_MAXIMIZED (2): redesenha. Minimizado (1) não.
            if wparam.0 != 1 {
                j.redimensionar();
            }
        }
        WM_DPICHANGED => {
            j.escala = GetDpiForWindow(hwnd) as f32 / 96.0;
            let sugerido = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(hwnd, None, sugerido.left, sugerido.top, largura_ret(*sugerido), altura_ret(*sugerido), SWP_NOZORDER | SWP_NOACTIVATE);
            j.recriar_tela();
            j.redimensionar();
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            if j.ticks <= 2 {
                diagnostico("pintura", &format!("tick {} {}", j.ticks, if j.tela.is_some() { "com tela" } else { "SEM TELA (branca)" }));
            }
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            j.desenhar(hdc);
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam.0 as *mut windows::Win32::UI::WindowsAndMessaging::MINMAXINFO);
            info.ptMinTrackSize = POINT {
                x: px(j.escala, JANELA_LARGURA_MINIMA) + px(j.escala, 16),
                y: px(j.escala, JANELA_ALTURA_MINIMA) + px(j.escala, 39),
            };
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            j.mouse_moveu(x, y);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            j.mouse_pressionou(x, y);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (x, y) = (lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            j.mouse_soltou(x, y);
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            // A roda chega em coordenadas da tela: converte para a janela.
            let delta = (wparam.0 >> 16) as i16 as i32;
            let mut ponto = POINT {
                x: lparam.0 as i16 as i32,
                y: (lparam.0 >> 16) as i16 as i32,
            };
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut ponto);
            }
            j.rolar(delta, ponto.x, ponto.y);
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            j.tecla(wparam.0 as usize);
            return LRESULT(0);
        }
        WM_COMMAND => {
            let id_ctrl = (wparam.0 & 0xFFFF) as usize;
            let notificacao = (wparam.0 >> 16) as usize;
            j.comando_campo(id_ctrl, notificacao, lparam.0 as isize);
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            // wparam = HDC do controle; lparam = HWND dele.
            let hdc = HDC(wparam.0 as *mut core::ffi::c_void);
            return j.cor_campo(hdc);
        }
        WM_SETCURSOR => {
            if (lparam.0 as usize & 0xFFFF) == 1 && j.cursor_mao((lparam.0 >> 16) as usize) {
                unsafe {
                    let mao = LoadCursorW(None, windows::Win32::UI::WindowsAndMessaging::IDC_HAND).unwrap_or_default();
                    windows::Win32::UI::WindowsAndMessaging::SetCursor(Some(mao));
                }
                return LRESULT(1);
            }
        }
        WM_SYSCOMMAND => {
            if wparam.0 & 0xFFF0 == SC_MINIMIZE {
                j.minimizar();
            }
        }
        WM_CLOSE => {
            j.fechar();
            return LRESULT(0);
        }
        WM_DESTROY => {
            diagnostico("WM_DESTROY", &format!("ticks={}, sair={}, foco_ativo={}", j.ticks, j.sair, j.ponte.foco_ativo));
            PostQuitMessage(0);
            unsafe {
                JANELA_PTR = std::ptr::null_mut();
            }
        }
        WM_COMBO_ESCOLHEU => {
            j.combo_escolheu(lparam.0 as usize);
            return LRESULT(0);
        }
        WM_TIMER => {
            if wparam.0 == TIMER_PRINCIPAL {
                j.tick();
                return LRESULT(0);
            }
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl Janela {
    /// Minimizar: fica na barra; vai para os ícones ocultos só se a
    /// opção das Configurações estiver ligada (igual ao Python).
    pub(crate) fn minimizar(&mut self) {
        let (minimizar_ocultos, _) = self.ponte.comportamento_janela();
        if minimizar_ocultos {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    /// Pinta a janela agora (antes de um trabalho que trava a thread).
    pub(crate) fn pintar_agora(&mut self) {
        self.despertar();
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(self.hwnd);
        }
    }

    pub(crate) fn mostrar(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
        self.despertar();
    }

    pub(crate) fn modal_aberto(&self) -> bool {
        self.modais_abertos > 0
    }

    /// Mudanca estrutural: refaz o layout FORA da pintura (aqui, na hora)
    /// e pede redesenho. Dentro da pintura/layout, so pede redesenho;
    /// o layout pendente e feito no proximo despertar fora dela.
    pub(crate) fn despertar(&mut self) {
        self.layout_sujo = true;
        if !self.em_desenho && !self.em_layout {
            self.relayout();
        }
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// So redesenho (hover, pressionado, foco): layout nao muda.
    pub(crate) fn despertar_visual(&mut self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub(crate) fn recriar_tela(&mut self) {
        self.tela = None;
        self.criar_campos();
    }

    pub(crate) fn redimensionar(&mut self) {
        let mut cliente = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut cliente);
        }
        let (largura, altura) = (cliente.right, cliente.bottom);
        self.escala = unsafe { GetDpiForWindow(self.hwnd) as f32 / 96.0 };
        if largura <= 0 || altura <= 0 {
            return;
        }
        if self.tela.is_none() {
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::GetDC(Some(self.hwnd));
                self.tela = Some(Tela::nova(largura, altura, self.escala, hdc));
                windows::Win32::Graphics::Gdi::ReleaseDC(Some(self.hwnd), hdc);
            }
            if let Some(t) = &self.tela {
                let fonte = t.fontes.pegar(Fonte::Dez);
                let ids: Vec<CampoId> = self.edits.keys().copied().collect();
                for id in ids {
                    self.aplicar_fonte_campo(id, fonte);
                }
            }
        }
        if let Some(t) = &mut self.tela {
            t.redimensionar(largura, altura);
        }
        self.layout_sujo = true;
        self.relayout();
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Recalcula o layout da aba atual (só quando algo mudou).
    pub(crate) fn relayout(&mut self) {
        if !self.layout_sujo || self.em_layout || self.em_desenho {
            return;
        }
        self.em_layout = true;
        let Some(tela) = &mut self.tela else {
            return;
        };
        let mut cliente = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut cliente);
        }
        let topo = px(self.escala, 68 + 34 + 8);
        self.topo_pagina = topo;
        let largura = cliente.right;
        let altura = cliente.bottom - topo - px(self.escala, 8);
        let escala = self.escala;
        let aba = self.aba;
        let dados = super::paginas::DadosPagina {
            ponte: &self.ponte,
            foto: self.foto.as_ref().unwrap_or(&FOTO_VAZIA),
            prioridade: &self.prioridade,
            cpu_linhas: &self.cpu_linhas,
            valvula_registro: &self.valvula_registro,
            campos: &self.campos_texto,
            ativando: self.ativando,
        };
        let mut layout = super::paginas::montar(tela, escala, aba, largura, altura.max(1), &dados, &self.ui);
        // Deslocamentos guardados por região, limitados ao conteúdo.
        for regiao in &mut layout.regioes {
            let id = regiao.id;
            let maximo = (regiao.altura - altura_ret(regiao.viewport)).max(0);
            let padrao = if id == RegiaoId::Registro { maximo } else { 0 };
            let atual = self.offsets.get(&id).copied().unwrap_or(padrao).clamp(0, maximo);
            regiao.offset = atual;
            self.offsets.insert(id, atual);
        }
        self.layout = Some(layout);
        self.layout_sujo = false;
        self.aposentar_campos();
        self.em_layout = false;
    }

    // ---- mouse ------------------------------------------------------

    fn mouse_moveu(&mut self, x: i32, y: i32) {
        self.ui.mouse = POINT { x, y };
        if let Some((id_regiao, _inicio, offset_inicio)) = self.arrastando_rolagem {
            // Arrastando o polegar da rolagem.
            if let Some(layout) = &self.layout {
                if let Some(regiao) = layout.regioes.iter().find(|r| r.id == id_regiao) {
                    let alt = altura_ret(regiao.viewport);
                    let faixa = (regiao.altura - alt).max(1);
                    let comprimento = ((alt as f64 * alt as f64 / regiao.altura as f64).round() as i32)
                        .max(px(self.escala, 32))
                        .min(alt);
                    let base = (alt - comprimento).max(1);
                    let deslocamento = y - self.topo_pagina - regiao.viewport.top - comprimento / 2;
                    let novo = (offset_inicio + (deslocamento * faixa / base).max(0)).clamp(0, faixa);
                    self.definir_offset(id_regiao, novo);
                }
            }
            return;
        }
        let novo = self.item_em(x, y).map(|(i, _)| i);
        if novo != self.ui.hover {
            self.ui.hover = novo;
            self.despertar_visual();
        }
    }

    fn mouse_pressionou(&mut self, x: i32, y: i32) {
        self.ui.mouse = POINT { x, y };
        // Polegar da rolagem?
        if let Some(id_regiao) = self.polegar_em(x, y) {
            if let Some(regiao) = self.layout.as_ref().and_then(|l| l.regioes.iter().find(|r| r.id == id_regiao)) {
                self.arrastando_rolagem = Some((id_regiao, y, regiao.offset));
            }
            unsafe {
                SetCapture(self.hwnd);
            }
            return;
        }
        if let Some((id, _)) = self.item_em(x, y) {
            self.ui.pressionado = Some(id.clone());
            self.ui.foco = Some(id);
            self.despertar();
        } else {
            self.ui.foco = None;
            self.despertar();
        }
    }

    fn mouse_soltou(&mut self, x: i32, y: i32) {
        if self.arrastando_rolagem.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
            return;
        }
        if let Some(pressionado) = self.ui.pressionado.take() {
            if let Some((id, _)) = self.item_em(x, y) {
                if id == pressionado {
                    self.ativar(&id);
                }
            }
            self.despertar();
        }
    }

    /// Alvo sob o mouse: abas, cartão, itens da página (nessa ordem).
    pub(crate) fn item_em(&self, x: i32, y: i32) -> Option<(Id, RECT)> {
        if let Some((id, r)) = self.cartao_botoes.iter().find(|(_, r)| contem(*r, x, y)) {
            return Some((id.clone(), *r));
        }
        for (i, r) in self.abas_ret.iter().enumerate() {
            if contem(*r, x, y) {
                return Some((Id::Aba(i), *r));
            }
        }
        if y < self.topo_pagina {
            return None;
        }
        let layout = self.layout.as_ref()?;
        for (indice, regiao) in layout.regioes.iter().enumerate().rev() {
            let viewport = self.viewport_tela(regiao);
            if !contem(viewport, x, y) {
                continue;
            }
            let (lx, ly) = (x - viewport.left, y - viewport.top + regiao.offset);
            for item in layout.itens.iter().rev().filter(|i| i.regiao == indice) {
                if item.id != Id::Nenhum && contem(item.ret, lx, ly) {
                    return Some((item.id.clone(), deslocar(item.ret, viewport.left, viewport.top - regiao.offset)));
                }
            }
            // Região fixa cobre o que está embaixo: não atravessa.
            if regiao.fixa {
                return None;
            }
        }
        None
    }

    /// Viewport de uma região em coordenadas da tela (página já rolada).
    pub(crate) fn viewport_tela(&self, regiao: &Regiao) -> RECT {
        let Some(layout) = &self.layout else {
            return regiao.viewport;
        };
        let deslocamento_pagina = if regiao.fixa { 0 } else { layout.regioes[0].offset };
        RECT {
            top: regiao.viewport.top - deslocamento_pagina + self.topo_pagina,
            bottom: regiao.viewport.bottom - deslocamento_pagina + self.topo_pagina,
            ..regiao.viewport
        }
    }

    fn polegar_em(&self, x: i32, y: i32) -> Option<RegiaoId> {
        let layout = self.layout.as_ref()?;
        for regiao in &layout.regioes {
            if regiao.altura <= altura_ret(regiao.viewport) {
                continue;
            }
            let viewport = self.viewport_tela(regiao);
            let Some(polegar) = ret_polegar(regiao, viewport, self.escala) else {
                continue;
            };
            if contem(polegar, x, y) {
                return Some(regiao.id);
            }
        }
        None
    }

    pub(crate) fn definir_offset(&mut self, id: RegiaoId, novo: i32) {
        self.offsets.insert(id, novo);
        if let Some(layout) = &mut self.layout {
            if let Some(r) = layout.regioes.iter_mut().find(|r| r.id == id) {
                let maximo = (r.altura - altura_ret(r.viewport)).max(0);
                r.offset = novo.clamp(0, maximo);
            }
        }
        self.aposentar_campos();
        self.despertar();
    }

    fn rolar(&mut self, delta: i32, x: i32, y: i32) {
        let passos = delta / 120;
        if passos == 0 {
            return;
        }
        let Some(layout) = &self.layout else {
            return;
        };
        // A região mais interna sob o mouse que consegue rolar; senão a página.
        let mut alvo: Option<RegiaoId> = None;
        for regiao in layout.regioes.iter().rev() {
            let viewport = self.viewport_tela(regiao);
            if contem(viewport, x, y) {
                if regiao.altura > altura_ret(regiao.viewport) {
                    alvo = Some(regiao.id);
                }
                break;
            }
        }
        let alvo = alvo.or_else(|| {
            let pagina = layout.regioes.first()?;
            (pagina.altura > altura_ret(pagina.viewport)).then(|| pagina.id)
        });
        let Some(alvo) = alvo else {
            return;
        };
        if let Some(regiao) = layout.regioes.iter().find(|r| r.id == alvo) {
            let novo = regiao.offset - passos * px(self.escala, 48);
            self.definir_offset(alvo, novo);
        }
    }

    // ---- teclado ----------------------------------------------------

    pub(crate) fn tecla(&mut self, codigo: usize) {
        // Popup de escolha aberto tem a vez (ele captura o teclado).
        if self.ui.combo_aberto.is_some() {
            return;
        }
        if let Some(cartao) = &self.cartao {
            if codigo == VK_ESCAPE {
                match cartao {
                    Cartao::Assistente { .. } => self.encerrar_assistente(),
                    Cartao::Atalho => self.responder_atalho("nao"),
                }
                return;
            }
            let ids: Vec<Id> = self.cartao_botoes.iter().map(|(id, _)| id.clone()).collect();
            if !ids.is_empty() {
                let atual = ids.iter().position(|id| self.ui.foco == Some(id.clone())).unwrap_or(0);
                let proximo = match codigo {
                    VK_TAB => Some((atual + 1) % ids.len()),
                    VK_RETURN | VK_SPACE => {
                        self.ativar(&ids[atual].clone());
                        None
                    }
                    _ => None,
                };
                if let Some(p) = proximo {
                    self.ui.foco = Some(ids[p].clone());
                }
                self.despertar();
            }
            return;
        }
        match codigo {
            VK_TAB => self.mover_foco(),
            VK_RETURN | VK_SPACE => {
                if let Some(id) = self.ui.foco.clone() {
                    if self.foco_em_campo() {
                        self.ao_sair_campo_da_foco();
                    }
                    self.ativar(&id);
                }
            }
            VK_ESCAPE => {
                if let Some(id) = self.ui.combo_aberto.take() {
                    let _ = id;
                }
                self.despertar();
            }
            VK_NEXT | VK_PRIOR => {
                if let Some(layout) = &self.layout {
                    let pagina = &layout.regioes[0];
                    let novo = pagina.offset + if codigo == VK_NEXT { altura_ret(pagina.viewport) } else { -altura_ret(pagina.viewport) };
                    self.definir_offset(pagina.id, novo);
                }
            }
            VK_DOWN | VK_UP => {
                if let Some(layout) = &self.layout {
                    let pagina = &layout.regioes[0];
                    let novo = pagina.offset + if codigo == VK_DOWN { px(self.escala, 40) } else { -px(self.escala, 40) };
                    self.definir_offset(pagina.id, novo);
                }
            }
            VK_LEFT | VK_RIGHT => {
                if let Some(Id::Aba(i)) = self.ui.foco.clone() {
                    let n = ABAS.len() as i32;
                    let novo = (i as i32 + if codigo == VK_RIGHT { 1 } else { -1 + n }).rem_euclid(n) as usize;
                    self.ui.foco = Some(Id::Aba(novo));
                    self.despertar();
                }
            }
            _ => {}
        }
    }

    /// Foco de teclado está numa caixa de texto nativa?
    pub(crate) fn foco_em_campo(&self) -> bool {
        unsafe {
            let foco = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus();
            self.edits.values().any(|h| *h == foco)
        }
    }

    fn ao_sair_campo_da_foco(&mut self) {
        unsafe {
            let foco = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus();
            if let Some((id, _)) = self.edits.iter().find(|(_, h)| **h == foco) {
                let id = *id;
                self.ao_sair_campo(id);
            }
        }
    }

    /// Tab / Shift+Tab: passa pelos itens focáveis da aba, na ordem de leitura.
    fn mover_foco(&mut self) {
        let ordem = self.ordem_foco();
        if ordem.is_empty() {
            return;
        }
        let shift = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(VK_SHIFT as i32) } < 0;
        let atual = ordem.iter().position(|id| self.ui.foco == Some(id.clone()));
        let proximo = match (atual, shift) {
            (Some(i), false) => (i + 1) % ordem.len(),
            (Some(i), true) => (i + ordem.len() - 1) % ordem.len(),
            (None, false) => 0,
            (None, true) => ordem.len() - 1,
        };
        self.focar(Some(ordem[proximo].clone()));
        self.trazer_foco_na_tela();
        self.despertar();
    }

    /// Põe o foco de teclado num item; se for caixa de texto, o foco
    /// vai para o controle nativo (com o texto selecionado).
    pub(crate) fn focar(&mut self, id: Option<Id>) {
        self.ui.foco = id.clone();
        unsafe {
            if let Some(campo) = id.as_ref().and_then(campo_da_id) {
                if let Some(hwnd) = self.edits.get(&campo) {
                    let _ = SetFocus(Some(*hwnd));
                    let _ = SendMessageW(*hwnd, EM_SETSEL as u32, Some(WPARAM(0)), Some(LPARAM(-1)));
                    return;
                }
            }
            if id.is_some() {
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }

    pub(crate) fn ordem_foco(&self) -> Vec<Id> {
        let mut ordem: Vec<Id> = (0..ABAS.len()).map(Id::Aba).collect();
        if let Some(layout) = &self.layout {
            // Itens e caixas de texto na ordem de leitura (região, depois y).
            let mut posicoes: Vec<(usize, i32, Id)> = Vec::new();
            for item in &layout.itens {
                if item.id != Id::Nenhum && focavel(&item.id) {
                    posicoes.push((item.regiao, item.ret.top, item.id.clone()));
                }
            }
            for (id_campo, ret, regiao) in &layout.campos {
                posicoes.push((*regiao, ret.top, id_campo.id()));
            }
            posicoes.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            for (_, _, id) in posicoes {
                if !ordem.contains(&id) {
                    ordem.push(id);
                }
            }
        }
        ordem
    }

    /// Rola a página para o item com foco de teclado aparecer.
    fn trazer_foco_na_tela(&mut self) {
        let Some(id) = self.ui.foco.clone() else {
            return;
        };
        let Some(layout) = &self.layout else {
            return;
        };
        let Some(item) = layout.itens.iter().find(|i| i.id == id) else {
            return;
        };
        let Some(regiao) = layout.regioes.get(item.regiao) else {
            return;
        };
        if regiao.fixa || regiao.id == layout.regioes[0].id {
            return;
        }
        // Região interna: rola a página até o viewport da caixa.
        let pagina = &layout.regioes[0];
        let topo_tela = regiao.viewport.top - pagina.offset;
        let base_tela = regiao.viewport.bottom - pagina.offset;
        let alt = altura_ret(pagina.viewport);
        if topo_tela < 0 {
            self.definir_offset(pagina.id, regiao.viewport.top);
        } else if base_tela > alt {
            self.definir_offset(pagina.id, regiao.viewport.bottom - alt);
        }
    }

    fn cursor_mao(&mut self, _mensagem: usize) -> bool {
        let mouse = self.ui.mouse;
        matches!(self.item_em(mouse.x, mouse.y), Some((id, _)) if id != Id::Nenhum)
    }
}

/// Itens que recebem foco de teclado (o botão grande também: é o principal).
pub(crate) fn focavel(id: &Id) -> bool {
    !matches!(id, Id::Nenhum)
}

/// Caixa de texto de um Id, se for uma.
pub(crate) fn campo_da_id(id: &Id) -> Option<CampoId> {
    Some(match id {
        Id::VinculoNome => CampoId::VinculoNome,
        Id::CpuPersonalizado => CampoId::CpuPersonalizado,
        Id::CpuEspera => CampoId::CpuEspera,
        Id::ValvulaLimite => CampoId::ValvulaLimite,
        Id::IntervaloCustom => CampoId::IntervaloCustom,
        Id::RamCustom => CampoId::RamCustom,
        _ => return None,
    })
}

fn ret_polegar(regiao: &Regiao, viewport: RECT, escala: f32) -> Option<RECT> {
    let alt = altura_ret(viewport);
    if regiao.altura <= alt || alt <= 0 {
        return None;
    }
    let largura = px(escala, 8);
    let comprimento = ((alt as f64 * alt as f64 / regiao.altura as f64).round() as i32)
        .max(px(escala, 32))
        .min(alt);
    let base = (alt - comprimento).max(1);
    let pos = (base as f64 * regiao.offset as f64 / (regiao.altura - alt).max(1) as f64).round() as i32;
    Some(RECT {
        left: viewport.right - largura - px(escala, 2),
        top: viewport.top + pos,
        right: viewport.right - px(escala, 2),
        bottom: viewport.top + pos + comprimento,
    })
}

/// Foto vazia para antes da primeira leitura dos processos.
static FOTO_VAZIA: crate::ponte::FotoLista = crate::ponte::FotoLista {
    processos: Vec::new(),
    meu_pid: 0,
    pai_pid: 0,
    linhas: Vec::new(),
    oculto_mb: 0.0,
    total_mb: 0.0,
    livre_mb: 0.0,
};

pub(crate) const VK_SHIFT: usize = 0x10;

impl Janela {
    /// Nome do perfil sugerido no vínculo: o perfil atual.
    pub(crate) fn vinculo_perfil_padrao(&mut self) {
        self.ui.vinculo_perfil = self.ponte.perfil_atual.clone();
    }
}

// Desenho, campos e tick estão em desenhar.rs/acoes.rs; aqui só a casca.
