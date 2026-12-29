//! Cartão dentro da janela: assistente inicial e pergunta do atalho.

use super::*;

impl Janela {
    // ---- cartão dentro da janela ---------------------------------

    pub(crate) fn iniciar_cartao_inicial(&mut self) {
        if self.ponte.foco_ativo {
            return; // assistente espera o foco desativar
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
    }

    pub(crate) fn fechar_controles_cartao(&mut self) {
        for hwnd in self.cartao_controles.drain(..) {
            // SAFETY: controle vivo do cartão.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }

    pub(crate) fn fechar_cartao(&mut self) {
        if let Some(Cartao::Assistente { itens, .. }) = &self.cartao {
            let itens = itens.clone();
            self.ponte.concluir_assistente(&itens);
        }
        self.cartao = None;
        self.fechar_controles_cartao();
        self.depois_cartao();
    }

    pub(crate) fn desenhar_cartao(&mut self) {
        self.fechar_controles_cartao();
        let (titulo, texto, botoes, aba_cartao): (String, String, Vec<&str>, Option<usize>) =
            match &self.cartao {
            Some(Cartao::Assistente { itens, indice }) => {
                let etapa = itens[*indice];
                let (posicao, total) = posicao_na_aba_assistente(itens, *indice);
                (
                    etapa.titulo.to_string(),
                    format!(
                        "{}\n\n{} — item {} de {} desta aba",
                        etapa.texto, etapa.aba, posicao, total
                    ),
                    vec!["Continuar", "Pular etapa", "Pular assistente"],
                    ABAS.iter().position(|a| *a == etapa.aba),
                )
            }
            Some(Cartao::Atalho) => (
                "Atalho na Área de Trabalho".to_string(),
                "Quer um atalho do Modo Foco na Área de Trabalho? \
                 Sem atalho nem fixado na barra, ele pergunta toda abertura."
                    .to_string(),
                vec!["Sim", "Não", "Não perguntar novamente"],
                None,
            ),
            None => return,
        };
        if let Some(aba) = aba_cartao {
            self.mostrar_aba(aba);
        }
        let largura = (self.largura_cliente() - self.px(80)).min(self.px(560));
        let x = (self.largura_cliente() - largura) / 2;
        let y = self.px(150);
        let altura_texto = altura_texto(&texto, largura - self.px(36), self.escala);
        let altura = self.px(64) + altura_texto + self.px(56);
        let painel = self.criar_solto(
            "STATIC",
            "",
            SS_LEFT | WS_BORDER.0,
            x,
            y,
            largura,
            altura,
            -1,
            self.fonte_normal,
        );
        self.cartao_controles.push(painel);
        let titulo_hwnd = self.criar_solto(
            "STATIC",
            &titulo,
            SS_LEFT,
            x + self.px(18),
            y + self.px(14),
            largura - self.px(36),
            self.px(30),
            -1,
            self.fonte_titulo,
        );
        self.cartao_controles.push(titulo_hwnd);
        let texto_hwnd = self.criar_solto(
            "STATIC",
            &texto,
            SS_LEFT,
            x + self.px(18),
            y + self.px(50),
            largura - self.px(36),
            altura_texto,
            -1,
            self.fonte_normal,
        );
        self.cartao_controles.push(texto_hwnd);
        let ids = [ID_CARTAO_1, ID_CARTAO_2, ID_CARTAO_3];
        let mut bx = x + self.px(18);
        for (indice, rotulo) in botoes.iter().enumerate() {
            let largura_botao = self.px(if rotulo.len() > 14 { 190 } else { 130 });
            let botao = self.criar_solto(
                "BUTTON",
                rotulo,
                BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
                bx,
                y + altura - self.px(46),
                largura_botao,
                self.px(32),
                ids[indice],
                self.fonte_normal,
            );
            self.cartao_controles.push(botao);
            bx += largura_botao + self.px(8);
        }
        if let Some(primeiro) = self.cartao_controles.last() {
            // SAFETY: botão vivo do cartão.
            unsafe {
                let _ = SetFocus(Some(*primeiro));
            }
        }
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
            // SAFETY: controle recém-criado; cartão fica por cima.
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
                self.depois_cartao();
            }
            None => {}
        }
    }
}
