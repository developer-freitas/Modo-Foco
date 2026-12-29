//! Janela principal Win32 nativa:
//! - Cabeçalho compacto igual ao React (ícone 32x32 + título + subtítulo + memória)
//! - 7 abas escuras owner-drawn com sublinhado azul #1f6feb (sem brilho branco do SysTabControl32)
//! - Desenho de cartões #161b22, caixas internas #1b222c, avisos e divisores no WM_PAINT com clip
//! - Barra inferior fixa (status + ATIVAR/DESATIVAR FOCO em largura total, nunca cortado)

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
        (rect.right - rect.left).max(self.px(500))
    }

    pub(crate) fn altura_cliente(&self) -> i32 {
        let mut rect = RECT::default();
        // SAFETY: janela viva.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rect);
        }
        (rect.bottom - rect.top).max(self.px(520))
    }

    /// Y máximo da área visível de página (para logo acima da barra inferior fixa
    /// ou acima do cartão encaixado quando visível).
    pub(crate) fn limite_inferior_pagina(&self) -> i32 {
        if let Some(cv) = self.cartao_visual {
            (cv.rect.top - self.px(8)).max(self.topo_pagina + self.px(60))
        } else {
            (self.y_divisor_barra - self.px(4)).max(self.topo_pagina + self.px(60))
        }
    }

    /// Altura visível da página (entre as abas e a barra inferior/cartão).
    pub(crate) fn altura_pagina(&self) -> i32 {
        (self.limite_inferior_pagina() - self.topo_pagina).max(self.px(80))
    }

    pub(crate) fn marcado_ui(&self, id: i32) -> bool {
        self.marcados_ui.get(&id).copied().unwrap_or(false)
    }

    pub(crate) fn definir_marcado_ui(&mut self, id: i32, valor: bool) {
        self.marcados_ui.insert(id, valor);
        if let Some(hwnd) = self.controle(id) {
            // SAFETY: repinta o checkbox/radio owner-drawn.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
    }

    pub(crate) fn alternar_ui(&mut self, id: i32) -> bool {
        let novo = !self.marcado_ui(id);
        self.definir_marcado_ui(id, novo);
        novo
    }

    pub(crate) fn controle(&self, id: i32) -> Option<HWND> {
        if id == ID_TOGGLE && !self.barra_toggle.is_invalid() {
            return Some(self.barra_toggle);
        }
        if (ID_ABA_BASE..ID_ABA_BASE + 7).contains(&id) {
            let hwnd = self.botoes_abas[(id - ID_ABA_BASE) as usize];
            if !hwnd.is_invalid() {
                return Some(hwnd);
            }
        }
        for hwnd in &self.cartao_controles {
            // SAFETY: controle vivo.
            if unsafe { GetDlgCtrlID(*hwnd) } == id {
                return Some(*hwnd);
            }
        }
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

    pub(crate) fn texto_estado_barra(&self) -> String {
        if self.ponte.foco_ativo {
            format!("● Foco ativo — perfil \"{}\"", self.ponte.perfil_em_uso)
        } else {
            "○ Foco desativado  ·  Atalho: Ctrl+Alt+F".to_string()
        }
    }

    pub(crate) fn texto_ram_cabecalho(&self) -> String {
        self.ponte
            .ram_status()
            .map(|r| {
                format!(
                    "Memória: {} GB usados de {} GB ({} GB livres)",
                    numero_br(r.usado_gb, 1),
                    numero_br(r.total_gb, 1),
                    numero_br(r.livre_gb, 1)
                )
            })
            .unwrap_or_else(|| "Memória: não consegui ler agora.".to_string())
    }

    pub(crate) fn atualizar_cabecalho(&mut self) {
        let estado = self.texto_estado_barra();
        if estado != self.estado_mostrado && !self.barra_estado.is_invalid() {
            definir_texto(self.barra_estado, &estado);
            self.estado_mostrado = estado;
            // SAFETY: repinta cor de status na barra inferior.
            unsafe {
                let _ = InvalidateRect(Some(self.barra_estado), None, true);
            }
        }
        let ram = self.texto_ram_cabecalho();
        if ram != self.ram_mostrada && !self.cabecalho_ram.is_invalid() {
            definir_texto(self.cabecalho_ram, &ram);
            self.ram_mostrada = ram;
            // SAFETY: repinta linha de memória.
            unsafe {
                let _ = InvalidateRect(Some(self.cabecalho_ram), None, true);
            }
        }
        if !self.barra_toggle.is_invalid() {
            let rotulo = if self.ponte.foco_ativo {
                "DESATIVAR FOCO"
            } else {
                "ATIVAR FOCO"
            };
            self.estilos_botoes.insert(
                ID_TOGGLE,
                EstiloDesenho::Heroi {
                    ativo: self.ponte.foco_ativo,
                },
            );
            if texto_controle(self.barra_toggle) != rotulo {
                definir_texto(self.barra_toggle, rotulo);
            }
            // SAFETY: repinta azul/vermelho do botão principal e trava durante atualização.
            unsafe {
                let _ = EnableWindow(self.barra_toggle, !self.ponte.atualizando);
                let _ = InvalidateRect(Some(self.barra_toggle), None, false);
            }
        }
    }

    pub(crate) fn criar_cabecalho(&mut self) {
        self.cabecalho_titulo = self.criar_solto(
            "STATIC",
            "Modo Foco",
            SS_LEFT,
            self.px(58),
            self.px(12),
            self.px(240),
            self.px(24),
            ID_CABECALHO_TITULO,
            self.fonte_display,
        );
        self.cabecalho_subtitulo = self.criar_solto(
            "STATIC",
            "Fecha o que distrai, segura o fundo e restaura tudo ao desativar.",
            SS_LEFT,
            self.px(58),
            self.px(35),
            self.px(480),
            self.px(18),
            ID_CABECALHO_SUBTITULO,
            self.fonte_pequena,
        );
        let ram = self.texto_ram_cabecalho();
        self.cabecalho_ram = self.criar_solto(
            "STATIC",
            &ram,
            SS_LEFT,
            self.px(58),
            self.px(53),
            self.px(420),
            self.px(18),
            ID_RAM_CABECALHO,
            self.fonte_pequena,
        );
        self.ram_mostrada = ram;

        // Barra inferior fixa (igual ao React: status + botão largura total 40px).
        let estado = self.texto_estado_barra();
        self.barra_estado = self.criar_solto(
            "STATIC",
            &estado,
            SS_LEFT,
            self.px(16),
            self.px(500),
            self.px(480),
            self.px(18),
            ID_ESTADO_CABECALHO,
            self.fonte_pequena_negrito,
        );
        self.estado_mostrado = estado;
        let texto_botao = if self.ponte.foco_ativo {
            "DESATIVAR FOCO"
        } else {
            "ATIVAR FOCO"
        };
        self.estilos_botoes.insert(
            ID_TOGGLE,
            EstiloDesenho::Heroi {
                ativo: self.ponte.foco_ativo,
            },
        );
        self.barra_toggle = self.criar_solto(
            "BUTTON",
            texto_botao,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.px(16),
            self.px(522),
            self.px(480),
            self.px(40),
            ID_TOGGLE,
            self.fonte_botao_grande,
        );
        self.posicionar_cabecalho_e_barra();
    }

    pub(crate) fn criar_abas(&mut self) {
        for (indice, nome) in ABAS.iter().enumerate() {
            let id = ID_ABA_BASE + indice as i32;
            self.estilos_botoes.insert(
                id,
                EstiloDesenho::Aba {
                    ativa: indice == self.aba,
                },
            );
            let hwnd = self.criar_solto(
                "BUTTON",
                nome,
                BS_OWNERDRAW as u32 | WS_TABSTOP.0,
                self.px(16),
                self.px(76),
                self.px(80),
                self.px(28),
                id,
                self.fonte_medium,
            );
            self.botoes_abas[indice] = hwnd;
        }
        self.posicionar_abas();
    }

    pub(crate) fn posicionar_cabecalho_e_barra(&mut self) {
        let larg = self.largura_cliente();
        let alt = self.altura_cliente();
        let pad = self.px(16);
        let x_texto = self.px(58);
        let larg_texto = (larg - x_texto - pad).max(self.px(200));

        let ram_texto = self.ram_mostrada.clone();
        let larg_ram = medir_largura_texto(self.hwnd, self.fonte_pequena, &ram_texto) + self.px(8);
        let ram_ao_lado = larg >= self.px(740);

        // SAFETY: controles do cabeçalho e barra inferior vivos.
        unsafe {
            if !self.cabecalho_titulo.is_invalid() {
                let w_titulo = if ram_ao_lado {
                    (larg_texto - larg_ram - self.px(12)).max(self.px(140))
                } else {
                    larg_texto
                };
                let _ = MoveWindow(
                    self.cabecalho_titulo,
                    x_texto,
                    self.px(11),
                    w_titulo,
                    self.px(24),
                    true,
                );
            }
            if !self.cabecalho_subtitulo.is_invalid() {
                let _ = MoveWindow(
                    self.cabecalho_subtitulo,
                    x_texto,
                    self.px(35),
                    larg_texto,
                    self.px(18),
                    true,
                );
            }
            if !self.cabecalho_ram.is_invalid() {
                if ram_ao_lado {
                    let _ = MoveWindow(
                        self.cabecalho_ram,
                        larg - pad - larg_ram,
                        self.px(14),
                        larg_ram,
                        self.px(18),
                        true,
                    );
                } else {
                    let _ = MoveWindow(
                        self.cabecalho_ram,
                        x_texto,
                        self.px(53),
                        larg_texto,
                        self.px(18),
                        true,
                    );
                }
            }
            self.y_divisor_barra = (alt - self.px(78)).max(self.px(200));
            if !self.barra_estado.is_invalid() {
                let _ = MoveWindow(
                    self.barra_estado,
                    pad,
                    self.y_divisor_barra + self.px(8),
                    (larg - pad * 2).max(self.px(120)),
                    self.px(18),
                    true,
                );
            }
            if !self.barra_toggle.is_invalid() {
                let _ = MoveWindow(
                    self.barra_toggle,
                    pad,
                    self.y_divisor_barra + self.px(28),
                    (larg - pad * 2).max(self.px(120)),
                    self.px(40),
                    true,
                );
            }
        }
    }

    pub(crate) fn posicionar_abas(&mut self) {
        let larg = self.largura_cliente();
        let pad = self.px(16);
        let y_inicio = if larg >= self.px(740) {
            self.px(64)
        } else {
            self.px(78)
        };
        let mut x = pad;
        let mut y = y_inicio;
        let limite = larg - pad;
        let alt_aba = self.px(28);
        let gap_x = self.px(4);
        let gap_y = self.px(4);

        for (indice, nome) in ABAS.iter().enumerate() {
            let hwnd = self.botoes_abas[indice];
            if hwnd.is_invalid() {
                continue;
            }
            let larg_aba = (medir_largura_texto(self.hwnd, self.fonte_medium, nome) + self.px(22))
                .max(self.px(58));
            if x > pad && x + larg_aba > limite {
                x = pad;
                y += alt_aba + gap_y;
            }
            // SAFETY: botão de aba vivo.
            unsafe {
                let _ = MoveWindow(hwnd, x, y, larg_aba, alt_aba, true);
            }
            x += larg_aba + gap_x;
        }
        self.y_divisor_abas = y + alt_aba + self.px(6);
        self.topo_pagina = self.y_divisor_abas + self.px(10);
    }

    pub(crate) fn mostrar_aba(&mut self, aba: usize) {
        if aba >= 7 {
            return;
        }
        self.aba = aba;
        for indice in 0..7 {
            let id = ID_ABA_BASE + indice as i32;
            self.estilos_botoes
                .insert(id, EstiloDesenho::Aba { ativa: indice == aba });
            if !self.botoes_abas[indice].is_invalid() {
                // SAFETY: repinta estado ativo/inativo da aba.
                unsafe {
                    let _ = InvalidateRect(Some(self.botoes_abas[indice]), None, false);
                }
            }
        }
        for (indice, pagina) in self.paginas.iter().enumerate() {
            if indice != aba {
                for (hwnd, _) in pagina {
                    // SAFETY: controle vivo.
                    unsafe {
                        let _ = ShowWindow(*hwnd, SW_HIDE);
                    }
                }
            }
        }
        self.aplicar_rolagem();
        self.atualizar_barra_rolagem();
        self.refresh_listas(true);
    }

    pub(crate) fn focar_aba_vizinha(&mut self, delta: i32, absoluto: Option<usize>) {
        let nova = match absoluto {
            Some(idx) => idx.min(6),
            None => ((self.aba as i32 + delta).rem_euclid(7)) as usize,
        };
        self.mostrar_aba(nova);
        let hwnd = self.botoes_abas[nova];
        if !hwnd.is_invalid() {
            // SAFETY: transfere foco de teclado para a aba selecionada.
            unsafe {
                let _ = SetFocus(Some(hwnd));
            }
        }
    }

    pub(crate) fn aplicar_rolagem(&self) {
        let rolagem = self.rolagem[self.aba];
        let y_min = self.topo_pagina;
        let y_max = self.limite_inferior_pagina();
        for (hwnd, base) in &self.paginas[self.aba] {
            let top = base.top - rolagem;
            let bottom = base.bottom - rolagem;
            let visivel = bottom > y_min && top < y_max;
            // SAFETY: controle vivo; esconde quem saiu completamente da área útil
            // para evitar pintura sobre o cabeçalho, abas ou barra inferior.
            unsafe {
                let _ = MoveWindow(
                    *hwnd,
                    base.left,
                    top,
                    base.right - base.left,
                    base.bottom - base.top,
                    false,
                );
                let _ = ShowWindow(*hwnd, if visivel { SW_SHOW } else { SW_HIDE });
            }
        }
        // SAFETY: mantém cabeçalho, abas, barra inferior e cartão sempre acima dos itens rolados.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        self.elevar_cromo();
    }

    pub(crate) fn elevar_cromo(&self) {
        let mut fixos = vec![
            self.cabecalho_titulo,
            self.cabecalho_subtitulo,
            self.cabecalho_ram,
            self.barra_estado,
            self.barra_toggle,
        ];
        fixos.extend(self.botoes_abas);
        fixos.extend(&self.cartao_controles);
        for hwnd in fixos {
            if !hwnd.is_invalid() {
                // SAFETY: traz cromo fixo e cartão para o topo da pilha Z.
                unsafe {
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
        // SAFETY: janela viva; estrutura local viva durante a chamada.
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
            x if x == SB_LINEUP.0 as u32 => atual - self.px(28),
            x if x == SB_LINEDOWN.0 as u32 => atual + self.px(28),
            x if x == SB_PAGEUP.0 as u32 => atual - pagina,
            x if x == SB_PAGEDOWN.0 as u32 => atual + pagina,
            x if x == SB_THUMBTRACK.0 as u32 => ((wparam.0 >> 16) & 0xffff) as i32,
            x if x == SB_BOTTOM.0 as u32 => i32::MAX / 2,
            x if x == SB_ENDSCROLL.0 as u32 => atual,
            _ => atual,
        };
        self.definir_rolagem(novo);
    }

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
                let id = GetDlgCtrlID(hwnd);
                self.estilos_botoes.remove(&id);
                self.marcados_ui.remove(&id);
                let _ = DestroyWindow(hwnd);
            }
        }
        self.paineis[aba].clear();
        self.mapa_ids[aba].clear();
        let largura = (self.largura_cliente() - self.px(32)).max(self.px(240));
        let x_inicial = self.px(16);
        let y_inicial = self.topo_pagina;
        let mut construtor = Construtor {
            janela: self,
            aba,
            x: x_inicial,
            y: y_inicial,
            largura,
            controles: Vec::new(),
            paineis: Vec::new(),
            prox_explicacao: ID_EXPLICACAO_BASE,
            prox_linha: ID_LINHA_BASE,
            prox_seta: ID_SETINHA_BASE,
            prox_nivel: ID_NIVEL_BASE,
            prox_ligacao: ID_LIGACAO_BASE,
            inicio_secao: None,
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
        let altura = construtor.y - y_inicial + construtor.px(14);
        let controles = std::mem::take(&mut construtor.controles);
        let paineis = std::mem::take(&mut construtor.paineis);
        self.paginas[aba] = controles;
        self.paineis[aba] = paineis;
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

    pub(crate) fn pintar(&self) {
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: par BeginPaint/EndPaint válido durante WM_PAINT.
        unsafe {
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if hdc.is_invalid() {
                return;
            }
            let mut cliente = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut cliente);
            let larg = cliente.right - cliente.left;

            // Fundo geral #0d1117.
            FillRect(hdc, &cliente, self.pincel_fundo);

            // Ícone real 32x32 do aplicativo no cabeçalho.
            if let Some(icone) = self.icone {
                let _ = DrawIconEx(
                    hdc,
                    self.px(16),
                    self.px(16),
                    icone,
                    self.px(32),
                    self.px(32),
                    0,
                    None,
                    DI_NORMAL,
                );
            }

            // Linha divisória 1px abaixo das abas.
            let caneta_borda = CreatePen(PS_SOLID, 1, COLORREF(COR_BORDA));
            let caneta_antiga = SelectObject(hdc, caneta_borda.into());
            let _ = MoveToEx(hdc, 0, self.y_divisor_abas, None);
            let _ = LineTo(hdc, larg, self.y_divisor_abas);

            // Área rolável das páginas com recorte rígido (nunca vaza sobre abas/barra).
            let y_limite = self.limite_inferior_pagina();
            let salvo = SaveDC(hdc);
            let _ = IntersectClipRect(hdc, 0, self.topo_pagina - self.px(4), larg, y_limite);
            let rolagem = self.rolagem[self.aba];
            for painel in &self.paineis[self.aba] {
                let r = RECT {
                    left: painel.rect.left,
                    top: painel.rect.top - rolagem,
                    right: painel.rect.right,
                    bottom: painel.rect.bottom - rolagem,
                };
                if r.bottom < self.topo_pagina - self.px(6) || r.top > y_limite + self.px(6) {
                    continue;
                }
                match painel.tipo {
                    TipoPainel::Secao => {
                        let pa = SelectObject(hdc, self.pincel_superficie.into());
                        let ca = SelectObject(hdc, caneta_borda.into());
                        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 10, 10);
                        let _ = SelectObject(hdc, pa);
                        let _ = SelectObject(hdc, ca);
                    }
                    TipoPainel::Interno => {
                        let pa = SelectObject(hdc, self.pincel_superficie_alt.into());
                        let ca = SelectObject(hdc, caneta_borda.into());
                        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 7, 7);
                        let _ = SelectObject(hdc, pa);
                        let _ = SelectObject(hdc, ca);
                    }
                    TipoPainel::MolduraLista => {
                        let pa = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                        let ca = SelectObject(hdc, caneta_borda.into());
                        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 6, 6);
                        let _ = SelectObject(hdc, pa);
                        let _ = SelectObject(hdc, ca);
                    }
                    TipoPainel::Divisor => {
                        let ca = SelectObject(hdc, caneta_borda.into());
                        let _ = MoveToEx(hdc, r.left, r.top, None);
                        let _ = LineTo(hdc, r.right, r.top);
                        let _ = SelectObject(hdc, ca);
                    }
                    TipoPainel::Aviso => {
                        let caneta_aviso = CreatePen(PS_SOLID, 1, COLORREF(COR_AVISO_TEXTO));
                        let pa = SelectObject(hdc, self.pincel_aviso.into());
                        let ca = SelectObject(hdc, caneta_aviso.into());
                        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 7, 7);
                        let _ = SelectObject(hdc, pa);
                        let _ = SelectObject(hdc, ca);
                        let _ = DeleteObject(caneta_aviso.into());
                    }
                }
            }
            let _ = RestoreDC(hdc, salvo);

            // Faixa opaca e divisor da barra inferior fixa.
            let rodape = RECT {
                left: 0,
                top: self.y_divisor_barra,
                right: larg,
                bottom: cliente.bottom,
            };
            FillRect(hdc, &rodape, self.pincel_fundo);
            let _ = SelectObject(hdc, caneta_borda.into());
            let _ = MoveToEx(hdc, 0, self.y_divisor_barra, None);
            let _ = LineTo(hdc, larg, self.y_divisor_barra);

            // Cartão encaixado (assistente ou atalho) acima da barra inferior.
            if let Some(cv) = self.cartao_visual {
                let area_cartao = RECT {
                    left: 0,
                    top: (cv.rect.top - self.px(6)).max(self.topo_pagina),
                    right: larg,
                    bottom: self.y_divisor_barra,
                };
                FillRect(hdc, &area_cartao, self.pincel_fundo);
                let caneta_forte = CreatePen(PS_SOLID, 1, COLORREF(COR_BORDA_FORTE));
                let pa = SelectObject(hdc, self.pincel_superficie.into());
                let ca = SelectObject(hdc, caneta_forte.into());
                let _ = RoundRect(
                    hdc,
                    cv.rect.left,
                    cv.rect.top,
                    cv.rect.right,
                    cv.rect.bottom,
                    12,
                    12,
                );
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(caneta_forte.into());

                // Linha azul sutil no topo do cartão.
                let faixa = RECT {
                    left: cv.rect.left + self.px(12),
                    top: cv.rect.top + 1,
                    right: cv.rect.right - self.px(12),
                    bottom: cv.rect.top + 3,
                };
                let pincel_azul = CreateSolidBrush(COLORREF(COR_AZUL));
                FillRect(hdc, &faixa, pincel_azul);

                // Bolinhas de progresso das abas (lado direito da saudação).
                if cv.mostrar_bolinhas && cv.total_abas > 0 {
                    let diametro = self.px(7);
                    let gap = self.px(5);
                    let larg_total =
                        cv.total_abas as i32 * diametro + (cv.total_abas as i32 - 1) * gap;
                    let mut dx = cv.rect.right - self.px(16) - larg_total;
                    let dy = cv.rect.top + self.px(15);
                    let pincel_inativo = CreateSolidBrush(COLORREF(COR_BORDA_FORTE));
                    let cp = SelectObject(hdc, GetStockObject(NULL_PEN));
                    for idx in 0..cv.total_abas {
                        let pb = if idx == cv.aba_atual {
                            pincel_azul
                        } else {
                            pincel_inativo
                        };
                        let pa_b = SelectObject(hdc, pb.into());
                        let _ = Ellipse(hdc, dx, dy, dx + diametro, dy + diametro);
                        let _ = SelectObject(hdc, pa_b);
                        dx += diametro + gap;
                    }
                    let _ = SelectObject(hdc, cp);
                    let _ = DeleteObject(pincel_inativo.into());
                }
                let _ = DeleteObject(pincel_azul.into());
            }

            let _ = SelectObject(hdc, caneta_antiga);
            let _ = DeleteObject(caneta_borda.into());
            let _ = EndPaint(self.hwnd, &ps);
        }
    }
}

pub(crate) fn detectar_escala_dpi(hwnd: HWND) -> f32 {
    // SAFETY: consulta DPI atual via GDI (já habilitado em Cargo.toml).
    unsafe {
        let hdc = GetDC(Some(hwnd));
        if hdc.is_invalid() {
            return 1.0;
        }
        let dpi = GetDeviceCaps(Some(hdc), LOGPIXELSX);
        ReleaseDC(Some(hwnd), hdc);
        if dpi > 0 {
            (dpi as f32 / 96.0).clamp(1.0, 2.5)
        } else {
            1.0
        }
    }
}

pub(crate) static mut JANELA_PTR: *mut Janela = std::ptr::null_mut();

pub(crate) fn janela() -> Option<&'static mut Janela> {
    // SAFETY: só a thread da interface acessa, e nenhum chamador segura
    // a referência atravessando chamada modal.
    unsafe {
        if JANELA_PTR.is_null() {
            None
        } else {
            Some(&mut *JANELA_PTR)
        }
    }
}

pub fn executar() -> Result<(), String> {
    // SAFETY: inicializa controles comuns padrão uma vez (zero SysTabControl32).
    unsafe {
        let controles = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        let _ = InitCommonControlsEx(&controles);
    }
    let ponte = EstadoPonte::carregar();
    // Ícone da bandeja: arquivo real do aplicativo na pasta de dados.
    let caminho_icone = ponte.pasta_dados.join("modo_foco.ico");
    if std::fs::read(&caminho_icone)
        .map(|b| b != ICONE_BYTES)
        .unwrap_or(true)
    {
        let _ = std::fs::write(&caminho_icone, ICONE_BYTES);
    }
    // SAFETY: módulo do próprio processo.
    let instancia = unsafe { GetModuleHandleW(None) }
        .map(|h| HINSTANCE(h.0))
        .unwrap_or_default();
    let classe_nome = largo("ModoFocoJanela");
    let icone = icone_aplicativo();
    // SAFETY: pincéis sólidos reaproveitados em toda a vida da janela.
    let pincel_fundo = unsafe { CreateSolidBrush(COLORREF(COR_FUNDO)) };
    let pincel_superficie = unsafe { CreateSolidBrush(COLORREF(COR_SUPERFICIE)) };
    let pincel_superficie_alt = unsafe { CreateSolidBrush(COLORREF(COR_SUPERFICIE_ALT)) };
    let pincel_aviso = unsafe { CreateSolidBrush(COLORREF(COR_AVISO_FUNDO)) };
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
            780,
            700,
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
    let escala = detectar_escala_dpi(hwnd);
    let foco_ativo = ponte.foco_ativo;
    let prioridade_marcados = ponte.niveis_prioridade();
    let px = |v: i32| (v as f32 * escala).round() as i32;
    let mut janela_estado = Box::new(Janela {
        hwnd,
        ponte,
        aba: 0,
        escala,
        icone,
        fonte_display: fonte_display(px(19)),
        fonte_titulo_secao: criar_fonte("Segoe UI Variable Display", px(16), FW_SEMIBOLD.0 as i32),
        fonte_subtitulo_secao: criar_fonte("Segoe UI Variable Text", px(14), FW_SEMIBOLD.0 as i32),
        fonte_normal: fonte(px(13), false),
        fonte_medium: criar_fonte("Segoe UI Variable Text", px(13), FW_MEDIUM.0 as i32),
        fonte_negrito: fonte(px(13), true),
        fonte_pequena: fonte(px(12), false),
        fonte_pequena_negrito: fonte(px(12), true),
        fonte_botao_grande: criar_fonte("Segoe UI Variable Text", px(14), FW_BOLD.0 as i32),
        fonte_mono: fonte_mono(px(12)),
        pincel_fundo,
        pincel_superficie,
        pincel_superficie_alt,
        pincel_aviso,
        cabecalho_titulo: HWND::default(),
        cabecalho_subtitulo: HWND::default(),
        cabecalho_ram: HWND::default(),
        botoes_abas: [HWND::default(); 7],
        y_divisor_abas: px(108),
        barra_estado: HWND::default(),
        barra_toggle: HWND::default(),
        y_divisor_barra: px(600),
        topo_pagina: px(118),
        paginas: Default::default(),
        paineis: Default::default(),
        estilos_botoes: HashMap::new(),
        marcados_ui: HashMap::new(),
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
        cartao_visual: None,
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
        ram_mostrada: String::new(),
        estado_mostrado: String::new(),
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
    let mut msg = MSG::default();
    loop {
        // SAFETY: msg local; janela principal viva até WM_QUIT.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        // Navegação por teclado nas 7 abas (ArrowLeft / ArrowRight / Home / End).
        if msg.message == WM_KEYDOWN {
            let id_foco = unsafe { GetDlgCtrlID(msg.hwnd) };
            if (ID_ABA_BASE..ID_ABA_BASE + 7).contains(&id_foco) {
                match msg.wParam.0 {
                    VK_LEFT => {
                        janela_estado.focar_aba_vizinha(-1, None);
                        continue;
                    }
                    VK_RIGHT => {
                        janela_estado.focar_aba_vizinha(1, None);
                        continue;
                    }
                    VK_HOME => {
                        janela_estado.focar_aba_vizinha(0, Some(0));
                        continue;
                    }
                    VK_END => {
                        janela_estado.focar_aba_vizinha(0, Some(6));
                        continue;
                    }
                    _ => {}
                }
            }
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
    // Limpa todos os recursos GDI criados pela janela principal (sem vazamento).
    unsafe {
        JANELA_PTR = std::ptr::null_mut();
        let _ = DeleteObject(janela_estado.fonte_display.into());
        let _ = DeleteObject(janela_estado.fonte_titulo_secao.into());
        let _ = DeleteObject(janela_estado.fonte_subtitulo_secao.into());
        let _ = DeleteObject(janela_estado.fonte_normal.into());
        let _ = DeleteObject(janela_estado.fonte_medium.into());
        let _ = DeleteObject(janela_estado.fonte_negrito.into());
        let _ = DeleteObject(janela_estado.fonte_pequena.into());
        let _ = DeleteObject(janela_estado.fonte_pequena_negrito.into());
        let _ = DeleteObject(janela_estado.fonte_botao_grande.into());
        let _ = DeleteObject(janela_estado.fonte_mono.into());
        let _ = DeleteObject(janela_estado.pincel_aviso.into());
        let _ = DeleteObject(janela_estado.pincel_superficie_alt.into());
        let _ = DeleteObject(janela_estado.pincel_superficie.into());
        let _ = DeleteObject(janela_estado.pincel_fundo.into());
    }
    limpar_recursos_dialogos();
    Ok(())
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let escala = janela().map(|j| j.escala).unwrap_or(1.0);
            // SAFETY: lparam aponta para MINMAXINFO vivo da chamada.
            unsafe {
                let info = &mut *(lparam.0 as *mut MINMAXINFO);
                info.ptMinTrackSize.x = (520.0 * escala).round() as i32;
                info.ptMinTrackSize.y = (560.0 * escala).round() as i32;
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            if let Some(j) = janela() {
                j.pintar();
                return LRESULT(0);
            }
            // SAFETY: fallback padrão.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SIZE => {
            if let Some(j) = janela() {
                j.posicionar_cabecalho_e_barra();
                j.posicionar_abas();
                j.posicionar_cartao();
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
        WM_DRAWITEM => {
            // SAFETY: lparam aponta para DRAWITEMSTRUCT vivo.
            let desenho = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            let id = desenho.CtlID as i32;
            if let Some(j) = janela() {
                let estilo = j
                    .estilos_botoes
                    .get(&id)
                    .copied()
                    .unwrap_or(EstiloDesenho::Secundario {
                        fundo: FundoControle::Superficie,
                    });
                let marcado_ui = j.marcado_ui(id);
                desenhar_controle_custom(desenho, estilo, marcado_ui);
            }
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            // SAFETY: lparam é o controle sendo pintado.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut std::ffi::c_void)) };
            let foco_ativo = janela().map(|j| j.ponte.foco_ativo).unwrap_or(false);
            let eh_static = msg == WM_CTLCOLORSTATIC;
            let (texto, fundo, usar_pincel) = match (msg, id) {
                (WM_CTLCOLORLISTBOX, _) => (COR_TEXTO_SEC, COR_SUPERFICIE_ALT, FundoCor::SuperficieAlt),
                (_, ID_ROTULO_AJUDA) => (COR_TEXTO_SEC, COR_SUPERFICIE, FundoCor::Superficie),
                (WM_CTLCOLOREDIT, _) => (COR_TEXTO, COR_SUPERFICIE_ALT, FundoCor::SuperficieAlt),
                (_, ID_CABECALHO_TITULO) => (COR_TEXTO, COR_FUNDO, FundoCor::Fundo),
                (_, ID_CABECALHO_SUBTITULO | ID_RAM_CABECALHO | ID_ROTULO_FUNDO) => {
                    (COR_TEXTO_APAGADO, COR_FUNDO, FundoCor::Fundo)
                }
                (_, ID_ESTADO_CABECALHO) => (
                    if foco_ativo {
                        COR_PERIGO_TEXTO
                    } else {
                        COR_TEXTO_APAGADO
                    },
                    COR_FUNDO,
                    FundoCor::Fundo,
                ),
                (_, ID_AVISO_VALVULA | ID_ROTULO_AVISO_INTERNO) => {
                    (COR_AVISO_TEXTO, COR_AVISO_FUNDO, FundoCor::Aviso)
                }
                (_, ID_CARTAO_SAUDACAO) => (COR_FOCO, COR_SUPERFICIE, FundoCor::Superficie),
                (_, ID_CARTAO_TITULO | ID_ROTULO_TITULO_SECAO | ID_ROTULO_NORMAL) => {
                    (COR_TEXTO, COR_SUPERFICIE, FundoCor::Superficie)
                }
                (_, ID_CARTAO_TEXTO | ID_ROTULO_SEC) => {
                    (COR_TEXTO_SEC, COR_SUPERFICIE, FundoCor::Superficie)
                }
                (_, ID_ROTULO_APAGADO) => (COR_TEXTO_APAGADO, COR_SUPERFICIE, FundoCor::Superficie),
                (_, ID_ROTULO_INTERNO) => (COR_TEXTO_APAGADO, COR_SUPERFICIE_ALT, FundoCor::SuperficieAlt),
                (_, ID_REGISTRO | ID_LIMITADOS | ID_VALVULA_REGISTRO) => {
                    (COR_TEXTO_SEC, COR_SUPERFICIE_ALT, FundoCor::SuperficieAlt)
                }
                _ => (COR_TEXTO, COR_SUPERFICIE, FundoCor::Superficie),
            };
            // SAFETY: wparam é o HDC do controle sendo pintado.
            unsafe {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut std::ffi::c_void);
                SetTextColor(hdc, COLORREF(texto));
                SetBkColor(hdc, COLORREF(fundo));
                SetBkMode(hdc, if eh_static { TRANSPARENT } else { OPAQUE });
            }
            if let Some(j) = janela() {
                let pincel = match usar_pincel {
                    FundoCor::Fundo => j.pincel_fundo,
                    FundoCor::Superficie => j.pincel_superficie,
                    FundoCor::SuperficieAlt => j.pincel_superficie_alt,
                    FundoCor::Aviso => j.pincel_aviso,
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

enum FundoCor {
    Fundo,
    Superficie,
    SuperficieAlt,
    Aviso,
}

/// Roda do mouse sobre lista/edit/combo rola o controle, não a página.
pub(crate) fn controle_com_rolagem_propria(x: i32, y: i32) -> bool {
    // SAFETY: ponto da tela da mensagem da roda.
    let hwnd = unsafe { WindowFromPoint(windows::Win32::Foundation::POINT { x, y }) };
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
