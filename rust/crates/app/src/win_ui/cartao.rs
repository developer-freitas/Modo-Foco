//! Cartão dentro da janela: assistente inicial e pergunta do atalho.
//! Encaixado acima da barra inferior fixa, mantendo cabeçalho, abas e ATIVAR FOCO visíveis.

use super::*;

impl Janela {
    pub(crate) fn iniciar_cartao_inicial(&mut self) {
        if self.ponte.foco_ativo {
            return;
        }
        let itens = self.ponte.itens_assistente();
        if !itens.is_empty() {
            self.abrir_cartao(Cartao::Assistente { itens, indice: 0 });
            return;
        }
        self.depois_cartao();
    }

    pub(crate) fn depois_cartao(&mut self) {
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

    pub(crate) fn abrir_cartao(&mut self, cartao: Cartao) {
        self.fechar_controles_cartao();
        self.cartao = Some(cartao);
        self.desenhar_cartao();
        self.reconstruir_pagina(self.aba);
    }

    pub(crate) fn fechar_controles_cartao(&mut self) {
        for hwnd in self.cartao_controles.drain(..) {
            // SAFETY: controle vivo do cartão.
            unsafe {
                let id = GetDlgCtrlID(hwnd);
                self.estilos_botoes.remove(&id);
                let _ = DestroyWindow(hwnd);
            }
        }
        self.cartao_visual = None;
    }

    pub(crate) fn fechar_cartao(&mut self) {
        if let Some(Cartao::Assistente { itens, .. }) = &self.cartao {
            let itens = itens.clone();
            self.ponte.concluir_assistente(&itens);
        }
        self.cartao = None;
        self.fechar_controles_cartao();
        self.reconstruir_pagina(self.aba);
        // SAFETY: limpa a região onde o cartão estava encaixado.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        self.depois_cartao();
    }

    pub(crate) fn desenhar_cartao(&mut self) {
        self.fechar_controles_cartao();
        let (saudacao, titulo, texto, botoes, aba_cartao, total_abas, aba_atual, mostrar_bolinhas): (
            String,
            String,
            String,
            Vec<&str>,
            Option<usize>,
            usize,
            usize,
            bool,
        ) = match &self.cartao {
            Some(Cartao::Assistente { itens, indice }) => {
                let etapa = itens[*indice];
                let (posicao, total) = posicao_na_aba_assistente(itens, *indice);
                let eh_ultimo = proximo_item_assistente(itens.len(), *indice).is_none();
                let tem_outra_aba = pular_aba_assistente(itens, *indice).is_some();
                let saud = if itens.len() >= 20 {
                    format!(
                        "Que bom te ver por aqui!  ·  {} — item {} de {}",
                        etapa.aba, posicao, total
                    )
                } else {
                    format!(
                        "Olha o que chegou de novo!  ·  {} — item {} de {}",
                        etapa.aba, posicao, total
                    )
                };
                let btns = if eh_ultimo {
                    vec!["Concluir", "Pular assistente"]
                } else if tem_outra_aba {
                    vec!["Continuar", "Pular etapa", "Pular assistente"]
                } else {
                    vec!["Continuar", "Pular assistente"]
                };
                // Calcula abas únicas presentes no assistente para as bolinhas de progresso.
                let mut abas_unicas: Vec<&'static str> = Vec::new();
                for it in itens {
                    if !abas_unicas.contains(&it.aba) {
                        abas_unicas.push(it.aba);
                    }
                }
                let aba_pos = abas_unicas.iter().position(|a| *a == etapa.aba).unwrap_or(0);
                (
                    saud,
                    etapa.titulo.to_string(),
                    etapa.texto.to_string(),
                    btns,
                    ABAS.iter().position(|a| *a == etapa.aba),
                    abas_unicas.len(),
                    aba_pos,
                    abas_unicas.len() > 1,
                )
            }
            Some(Cartao::Atalho) => (
                "Um atalho para abrir rapidinho?".to_string(),
                "Atalho na Área de Trabalho".to_string(),
                "Quer criar um atalho do Modo Foco na Área de Trabalho? \
                 Sem atalho nem fixado na barra, ele pergunta na próxima abertura."
                    .to_string(),
                vec!["Sim", "Não", "Não perguntar novamente"],
                None,
                0,
                0,
                false,
            ),
            None => return,
        };
        if let Some(aba) = aba_cartao {
            if self.aba != aba {
                self.mostrar_aba(aba);
            }
        }
        let largura = (self.largura_cliente() - self.px(32)).min(self.px(720));
        let x = (self.largura_cliente() - largura) / 2;
        let larg_bolinhas = if mostrar_bolinhas {
            total_abas as i32 * self.px(12) + self.px(8)
        } else {
            0
        };
        let alt_texto = medir_altura_texto(
            self.hwnd,
            self.fonte_normal,
            &texto,
            (largura - self.px(32)).max(self.px(120)),
        );
        // Quebra de botões se a janela estiver estreita (520×560).
        let alt_btn = self.px(30);
        let gap = self.px(6);
        let ids_3 = [ID_CARTAO_1, ID_CARTAO_2, ID_CARTAO_3];
        let ids_2 = [ID_CARTAO_1, ID_CARTAO_3];
        let mut linhas_btn = 1i32;
        let mut bx_sim = 0i32;
        for rotulo in &botoes {
            let w = (medir_largura_texto(self.hwnd, self.fonte_medium, rotulo) + self.px(24))
                .max(self.px(76))
                .min(largura - self.px(32));
            if bx_sim > 0 && bx_sim + w > largura - self.px(32) {
                linhas_btn += 1;
                bx_sim = 0;
            }
            bx_sim += w + gap;
        }
        let area_btns = linhas_btn * alt_btn + (linhas_btn - 1) * gap;
        let altura = self.px(56) + alt_texto + self.px(14) + area_btns + self.px(14);
        let y = (self.y_divisor_barra - altura - self.px(8)).max(self.topo_pagina);

        self.cartao_visual = Some(RetanguloCartao {
            rect: RECT {
                left: x,
                top: y,
                right: x + largura,
                bottom: y + altura,
            },
            total_abas,
            aba_atual,
            mostrar_bolinhas,
        });

        let saudacao_hwnd = self.criar_solto(
            "STATIC",
            &saudacao,
            SS_LEFT,
            x + self.px(16),
            y + self.px(11),
            (largura - self.px(32) - larg_bolinhas).max(self.px(120)),
            self.px(17),
            ID_CARTAO_SAUDACAO,
            self.fonte_pequena_negrito,
        );
        self.cartao_controles.push(saudacao_hwnd);

        let titulo_hwnd = self.criar_solto(
            "STATIC",
            &titulo,
            SS_LEFT,
            x + self.px(16),
            y + self.px(30),
            (largura - self.px(32)).max(self.px(120)),
            self.px(22),
            ID_CARTAO_TITULO,
            self.fonte_titulo_secao,
        );
        self.cartao_controles.push(titulo_hwnd);

        let texto_hwnd = self.criar_solto(
            "STATIC",
            &texto,
            SS_LEFT,
            x + self.px(16),
            y + self.px(55),
            (largura - self.px(32)).max(self.px(120)),
            alt_texto,
            ID_CARTAO_TEXTO,
            self.fonte_normal,
        );
        self.cartao_controles.push(texto_hwnd);

        let mut bx = x + self.px(16);
        let mut by = y + self.px(55) + alt_texto + self.px(12);
        let limite = x + largura - self.px(16);
        let mut botao_principal = None;
        for (indice, rotulo) in botoes.iter().enumerate() {
            let id = if botoes.len() == 2 {
                ids_2[indice]
            } else {
                ids_3[indice]
            };
            let estilo = if id == ID_CARTAO_1 {
                EstiloDesenho::Primario
            } else if id == ID_CARTAO_2 {
                EstiloDesenho::Secundario {
                    fundo: FundoControle::Superficie,
                }
            } else {
                EstiloDesenho::Fantasma {
                    fundo: FundoControle::Superficie,
                }
            };
            self.estilos_botoes.insert(id, estilo);
            let larg_px =
                (medir_largura_texto(self.hwnd, self.fonte_medium, rotulo) + self.px(24))
                    .max(self.px(76))
                    .min(largura - self.px(32));
            if bx > x + self.px(16) && bx + larg_px > limite {
                bx = x + self.px(16);
                by += alt_btn + gap;
            }
            let botao = self.criar_solto(
                "BUTTON",
                rotulo,
                BS_OWNERDRAW as u32 | WS_TABSTOP.0,
                bx,
                by,
                larg_px,
                alt_btn,
                id,
                self.fonte_medium,
            );
            if id == ID_CARTAO_1 {
                botao_principal = Some(botao);
            }
            self.cartao_controles.push(botao);
            bx += larg_px + gap;
        }
        if let Some(primeiro) = botao_principal {
            // SAFETY: foca o botão principal (Continuar / Concluir / Sim).
            unsafe {
                let _ = SetFocus(Some(primeiro));
            }
        }
        // SAFETY: pede ao WM_PAINT para desenhar o fundo arredondado e as bolinhas.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        self.aplicar_rolagem();
        self.atualizar_barra_rolagem();
    }

    pub(crate) fn posicionar_cartao(&mut self) {
        if self.cartao.is_some() {
            self.desenhar_cartao();
        }
    }

    pub(crate) fn criar_solto(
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
            // SAFETY: controle recém-criado; traz o cartão/cromo para cima.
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

    pub(crate) fn cartao_botao(&mut self, botao: i32) {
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
                self.reconstruir_pagina(self.aba);
                // SAFETY: limpa a região onde o cartão estava.
                unsafe {
                    let _ = InvalidateRect(Some(self.hwnd), None, false);
                }
                self.depois_cartao();
            }
            None => {}
        }
    }
}
