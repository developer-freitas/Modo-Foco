//! Janela principal: criação, laço de mensagens, abas e rolagem.

use super::*;

impl Janela {
    pub(crate) fn px(&self, valor: i32) -> i32 {
        (valor as f32 * self.escala).round() as i32
    }

    pub(crate) fn largura_cliente(&self) -> i32 {
        let mut rect = RECT::default();
        // SAFETY: janela viva.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rect);
        }
        (rect.right - rect.left).max(self.px(520))
    }

    pub(crate) fn altura_cliente(&self) -> i32 {
        let mut rect = RECT::default();
        // SAFETY: janela viva.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rect);
        }
        (rect.bottom - rect.top).max(self.px(560))
    }

    /// Altura visível da página (abaixo das abas).
    pub(crate) fn altura_pagina(&self) -> i32 {
        self.altura_cliente() - self.px(96)
    }

    pub(crate) fn controle(&self, id: i32) -> Option<HWND> {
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


pub(crate) static mut JANELA_PTR: *mut Janela = std::ptr::null_mut();

pub(crate) fn janela() -> Option<&'static mut Janela> {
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
        pincel_superficie: unsafe { CreateSolidBrush(COLORREF(COR_SUPERFICIE)) },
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
            // Subtítulo apagado (-2); cartão em superfície (-3..-5).
            // SAFETY: lparam é o controle sendo pintado.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut std::ffi::c_void)) };
            let (texto, fundo) = match id {
                -2 => (COR_TEXTO_APAGADO, COR_FUNDO),
                -5..=-3 => (COR_TEXTO, COR_SUPERFICIE),
                _ => (COR_TEXTO, COR_FUNDO),
            };
            // SAFETY: wparam é o HDC do controle sendo pintado.
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(hdc, COLORREF(texto));
                SetBkColor(hdc, COLORREF(fundo));
                SetBkMode(hdc, TRANSPARENT);
            }
            if let Some(j) = janela() {
                let pincel = if (-5..=-3).contains(&id) {
                    j.pincel_superficie
                } else {
                    j.pincel_fundo
                };
                return LRESULT(pincel.0 as isize);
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
pub(crate) fn controle_com_rolagem_propria(x: i32, y: i32) -> bool {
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
    pub(crate) fn criar_cabecalho(&mut self) {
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
            -2,
            self.fonte_normal,
        );
    }

    pub(crate) fn criar_abas(&mut self) {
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

    pub(crate) fn posicionar_abas(&self) {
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

    pub(crate) fn mostrar_aba(&mut self, aba: usize) {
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

    pub(crate) fn aplicar_rolagem(&self) {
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

    pub(crate) fn atualizar_barra_rolagem(&self) {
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

    pub(crate) fn definir_rolagem(&mut self, valor: i32) {
        let maximo = (self.altura_conteudo[self.aba] - self.altura_pagina()).max(0);
        self.rolagem[self.aba] = valor.clamp(0, maximo);
        self.aplicar_rolagem();
        self.atualizar_barra_rolagem();
    }

    pub(crate) fn rolar_pagina(&mut self, wparam: WPARAM) {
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
    pub(crate) fn guardar_campos(&mut self) {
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

    pub(crate) fn reconstruir_todas(&mut self) {
        self.guardar_campos();
        for aba in 0..7 {
            self.reconstruir_pagina(aba);
        }
        self.mostrar_aba(self.aba);
    }

    pub(crate) fn reconstruir_pagina(&mut self, aba: usize) {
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
