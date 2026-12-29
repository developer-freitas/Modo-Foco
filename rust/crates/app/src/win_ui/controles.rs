//! Controles Win32 nativos com visual exato do protótipo React:
//! - Tipografia Segoe UI Variable Display/Text + Cascadia Mono (fallback Segoe UI/Consolas)
//! - Medição REAL de altura via GDI `DT_CALCRECT | DT_WORDBREAK` (zero sobreposição)
//! - Botões, abas, setinhas, checkboxes e radios owner-drawn usando a fonte real (`WM_GETFONT`)
//! - Zero dependências novas (100% `Win32_Graphics_Gdi` + `Win32_UI_WindowsAndMessaging`)

use super::*;

/// `SendMessageW` na crate `windows 0.61` espera `Option`.
pub(crate) fn enviar(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: quem chama garante controle vivo e parâmetros válidos da mensagem.
    unsafe { SendMessageW(hwnd, msg, Some(wparam), Some(lparam)) }
}

pub(crate) static ICONE_BYTES: &[u8] = include_bytes!("../../resources/modo_foco.ico");

pub(crate) fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn pcwstr(texto: &[u16]) -> PCWSTR {
    PCWSTR(texto.as_ptr())
}

/// Formata número decimal com vírgula brasileira (ex.: 9,4).
pub(crate) fn numero_br(valor: f64, casas: usize) -> String {
    format!("{valor:.casas$}").replace('.', ",")
}

/// Ícone real do aplicativo embutido no executável (32x32 do .ico).
pub(crate) fn icone_aplicativo() -> Option<HICON> {
    if ICONE_BYTES.len() < 6 {
        return None;
    }
    let total = u16::from_le_bytes([ICONE_BYTES[4], ICONE_BYTES[5]]) as usize;
    let mut escolhida: Option<&[u8]> = None;
    for i in 0..total {
        let base = 6 + i * 16;
        if base + 16 > ICONE_BYTES.len() {
            break;
        }
        let largura = ICONE_BYTES[base];
        let tamanho = u32::from_le_bytes([
            ICONE_BYTES[base + 8],
            ICONE_BYTES[base + 9],
            ICONE_BYTES[base + 10],
            ICONE_BYTES[base + 11],
        ]) as usize;
        let deslocamento = u32::from_le_bytes([
            ICONE_BYTES[base + 12],
            ICONE_BYTES[base + 13],
            ICONE_BYTES[base + 14],
            ICONE_BYTES[base + 15],
        ]) as usize;
        if deslocamento + tamanho > ICONE_BYTES.len() {
            continue;
        }
        let dados = &ICONE_BYTES[deslocamento..deslocamento + tamanho];
        if largura == 32 {
            escolhida = Some(dados);
            break;
        }
        if escolhida.is_none() {
            escolhida = Some(dados);
        }
    }
    let dados = escolhida?;
    let mut alinhado = vec![0u32; dados.len().div_ceil(4)];
    // SAFETY: copia os bytes da entrada para buffer alinhado em DWORD.
    unsafe {
        std::ptr::copy_nonoverlapping(
            dados.as_ptr(),
            alinhado.as_mut_ptr().cast::<u8>(),
            dados.len(),
        );
    }
    let bytes_alinhados =
        // SAFETY: fatia sobre buffer alinhado vivo.
        unsafe { std::slice::from_raw_parts(alinhado.as_ptr().cast::<u8>(), dados.len()) };
    // SAFETY: entrada válida do .ico embutido, alinhada.
    unsafe {
        CreateIconFromResourceEx(
            bytes_alinhados,
            true,
            0x0003_0000,
            32,
            32,
            Default::default(),
        )
    }
    .ok()
}

pub(crate) fn criar_fonte(familia: &str, tamanho: i32, peso: i32) -> HFONT {
    let nome = largo(familia);
    // SAFETY: nome UTF-16 vivo durante a chamada; o chamador libera no encerramento.
    unsafe {
        CreateFontW(
            -tamanho,
            0,
            0,
            0,
            peso,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            pcwstr(&nome),
        )
    }
}

pub(crate) fn fonte(tamanho: i32, negrito: bool) -> HFONT {
    criar_fonte(
        "Segoe UI Variable Text",
        tamanho,
        if negrito {
            FW_SEMIBOLD.0 as i32
        } else {
            FW_NORMAL.0 as i32
        },
    )
}

pub(crate) fn fonte_display(tamanho: i32) -> HFONT {
    criar_fonte("Segoe UI Variable Display", tamanho, FW_BOLD.0 as i32)
}

pub(crate) fn fonte_mono(tamanho: i32) -> HFONT {
    criar_fonte("Cascadia Mono", tamanho, FW_NORMAL.0 as i32)
}

pub(crate) fn texto_controle(hwnd: HWND) -> String {
    // SAFETY: hwnd é controle vivo da janela.
    unsafe {
        let tamanho = GetWindowTextLengthW(hwnd);
        if tamanho <= 0 {
            return String::new();
        }
        let mut buffer = vec![0u16; tamanho as usize + 1];
        let lidos = GetWindowTextW(hwnd, &mut buffer);
        String::from_utf16_lossy(&buffer[..lidos.max(0) as usize])
    }
}

pub(crate) fn definir_texto(hwnd: HWND, texto: &str) {
    let texto_largo = largo(texto);
    // SAFETY: controle vivo; texto UTF-16 vivo durante a chamada.
    unsafe {
        let _ = SetWindowTextW(hwnd, pcwstr(&texto_largo));
    }
}

pub(crate) fn selecao_combo(hwnd: HWND) -> i32 {
    enviar(hwnd, 0x0147, WPARAM(0), LPARAM(0)).0 as i32 // CB_GETCURSEL
}

pub(crate) fn definir_selecao_combo(hwnd: HWND, indice: i32) {
    enviar(hwnd, 0x014E, WPARAM(indice as usize), LPARAM(0)); // CB_SETCURSEL
}

#[allow(dead_code)]
pub(crate) fn marcado(hwnd: HWND) -> bool {
    enviar(hwnd, 0x00F0, WPARAM(0), LPARAM(0)).0 != 0 // BM_GETCHECK
}

#[allow(dead_code)]
pub(crate) fn definir_marcado(hwnd: HWND, valor: bool) {
    enviar(
        hwnd,
        0x00F1, // BM_SETCHECK
        WPARAM(if valor { 1 } else { 0 }),
        LPARAM(0),
    );
}

pub(crate) fn lista_limpar(hwnd: HWND) {
    enviar(hwnd, 0x0184, WPARAM(0), LPARAM(0)); // LB_RESETCONTENT
}

pub(crate) fn lista_adicionar(hwnd: HWND, texto: &str) {
    let texto_largo = largo(texto);
    enviar(
        hwnd,
        0x0180, // LB_ADDSTRING
        WPARAM(0),
        LPARAM(texto_largo.as_ptr() as isize),
    );
}

pub(crate) fn lista_preencher(hwnd: HWND, linhas: &[String]) {
    lista_limpar(hwnd);
    for linha in linhas {
        lista_adicionar(hwnd, linha);
    }
    let total = enviar(hwnd, 0x018B, WPARAM(0), LPARAM(0)).0; // LB_GETCOUNT
    if total > 0 {
        enviar(hwnd, 0x0197, WPARAM((total - 1) as usize), LPARAM(0)); // LB_SETTOPINDEX
    }
}

pub(crate) fn mensagem(dono: HWND, titulo: &str, texto: &str) {
    let titulo_largo = largo(titulo);
    let texto_largo = largo(texto);
    // SAFETY: janela dona viva; textos vivos durante a chamada modal.
    unsafe {
        MessageBoxW(
            Some(dono),
            pcwstr(&texto_largo),
            pcwstr(&titulo_largo),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

pub(crate) fn perguntar_sim_nao(dono: HWND, titulo: &str, texto: &str) -> bool {
    let titulo_largo = largo(titulo);
    let texto_largo = largo(texto);
    // SAFETY: janela dona viva; textos vivos durante a chamada modal.
    let resultado = unsafe {
        MessageBoxW(
            Some(dono),
            pcwstr(&texto_largo),
            pcwstr(&titulo_largo),
            MB_YESNO | MB_ICONQUESTION,
        )
    };
    resultado.0 == 6 // IDYES
}

pub fn avisar_erro(erro: &str) {
    let titulo = largo("Modo Foco");
    let texto = largo(erro);
    // SAFETY: sem janela dona; textos vivos durante a chamada.
    unsafe {
        MessageBoxW(
            None,
            pcwstr(&texto),
            pcwstr(&titulo),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Mede altura real em pixels de um texto quebrado com a fonte exata do Windows.
pub(crate) fn medir_altura_texto(hwnd: HWND, hfont: HFONT, texto: &str, largura_px: i32) -> i32 {
    if texto.is_empty() {
        return 16;
    }
    // SAFETY: consulta HDC temporário da janela e sempre restaura/libera.
    unsafe {
        let hdc = GetDC(Some(hwnd));
        if hdc.is_invalid() {
            return altura_texto_aproximada(texto, largura_px, 1.0);
        }
        let antigo = SelectObject(hdc, hfont.into());
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: largura_px.max(40),
            bottom: 0,
        };
        let mut utf16 = largo(texto);
        let h = DrawTextW(
            hdc,
            &mut utf16,
            &mut rect,
            DT_LEFT | DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX,
        );
        let _ = SelectObject(hdc, antigo);
        ReleaseDC(Some(hwnd), hdc);
        h.max(16) + 2
    }
}

/// Mede largura real de uma linha única com a fonte exata (para abas e botões sem corte!).
pub(crate) fn medir_largura_texto(hwnd: HWND, hfont: HFONT, texto: &str) -> i32 {
    // SAFETY: consulta HDC temporário da janela e sempre restaura/libera.
    unsafe {
        let hdc = GetDC(Some(hwnd));
        if hdc.is_invalid() {
            return (texto.chars().count() as i32 * 7 + 16).max(40);
        }
        let antigo = SelectObject(hdc, hfont.into());
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 2000,
            bottom: 0,
        };
        let mut utf16 = largo(texto);
        let _ = DrawTextW(
            hdc,
            &mut utf16,
            &mut rect,
            DT_LEFT | DT_SINGLELINE | DT_CALCRECT | DT_NOPREFIX,
        );
        let _ = SelectObject(hdc, antigo);
        ReleaseDC(Some(hwnd), hdc);
        (rect.right - rect.left).max(12)
    }
}

pub(crate) fn altura_texto_aproximada(texto: &str, largura_px: i32, escala: f32) -> i32 {
    let chars = ((largura_px as f32 / escala.max(1.0)) / 6.3).max(18.0) as usize;
    let mut linhas = 0usize;
    for paragrafo in texto.split('\n') {
        let t = paragrafo.chars().count();
        linhas += (t / chars).max(1) + if t % chars > 0 { 1 } else { 0 };
    }
    ((linhas.max(1) as f32 * 16.5 + 4.0) * escala.max(1.0)).ceil() as i32
}

pub(crate) fn cor_do_fundo(fundo: FundoControle) -> u32 {
    match fundo {
        FundoControle::Fundo => COR_FUNDO,
        FundoControle::Superficie => COR_SUPERFICIE,
        FundoControle::SuperficieAlt => COR_SUPERFICIE_ALT,
    }
}

impl<'a> Construtor<'a> {
    pub(crate) fn px(&self, valor: i32) -> i32 {
        self.janela.px(valor)
    }

    /// Inicia um cartão de seção `#161b22` com borda `#2a3340` e padding `12px`/`10px`.
    pub(crate) fn abrir_secao(&mut self) {
        let x_ext = self.x;
        let larg_ext = self.largura;
        let y_topo = self.y;
        self.inicio_secao = Some((x_ext, larg_ext, y_topo));
        self.x = x_ext + self.px(12);
        self.largura = (larg_ext - self.px(24)).max(self.px(120));
        self.y = y_topo + self.px(10);
    }

    /// Fecha o cartão aberto e adiciona respiro vertical de `10px` (como `space-y-2.5`).
    pub(crate) fn fechar_secao(&mut self) {
        if let Some((x_ext, larg_ext, y_topo)) = self.inicio_secao.take() {
            let y_base = self.y + self.px(10);
            self.paineis.push(PainelVisual {
                rect: RECT {
                    left: x_ext,
                    top: y_topo,
                    right: x_ext + larg_ext,
                    bottom: y_base,
                },
                tipo: TipoPainel::Secao,
            });
            self.x = x_ext;
            self.largura = larg_ext;
            self.y = y_base + self.px(10);
        }
    }

    pub(crate) fn criar(
        &mut self,
        classe: &str,
        texto: &str,
        estilo: u32,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        id: i32,
        hfont: HFONT,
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
                Some(self.janela.hwnd),
                Some(HMENU(id as isize as *mut std::ffi::c_void)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        if !hwnd.is_invalid() {
            enviar(hwnd, WM_SETFONT, WPARAM(hfont.0 as usize), LPARAM(1));
            self.controles.push((
                hwnd,
                RECT {
                    left: x,
                    top: y,
                    right: x + largura,
                    bottom: y + altura,
                },
            ));
        }
        hwnd
    }

    pub(crate) fn espaco(&mut self, altura: i32) {
        self.y += self.px(altura);
    }

    pub(crate) fn divisor(&mut self) {
        self.espaco(6);
        self.paineis.push(PainelVisual {
            rect: RECT {
                left: self.x,
                top: self.y,
                right: self.x + self.largura,
                bottom: self.y + 1,
            },
            tipo: TipoPainel::Divisor,
        });
        self.espaco(9);
    }

    pub(crate) fn titulo_secao(&mut self, texto: &str) {
        let altura = self.px(22);
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_TITULO_SECAO,
            self.janela.fonte_titulo_secao,
        );
        self.y += altura + self.px(6);
    }

    pub(crate) fn subtitulo_secao(&mut self, texto: &str) {
        let altura = self.px(20);
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_TITULO_SECAO,
            self.janela.fonte_subtitulo_secao,
        );
        self.y += altura + self.px(5);
    }

    #[allow(dead_code)]
    pub(crate) fn rotulo(&mut self, texto: &str) {
        let altura = medir_altura_texto(self.janela.hwnd, self.janela.fonte_normal, texto, self.largura);
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_NORMAL,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(4);
    }

    pub(crate) fn rotulo_sec(&mut self, texto: &str) {
        let altura = medir_altura_texto(self.janela.hwnd, self.janela.fonte_normal, texto, self.largura);
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_SEC,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(4);
    }

    pub(crate) fn rotulo_apagado(&mut self, texto: &str) {
        let altura = medir_altura_texto(
            self.janela.hwnd,
            self.janela.fonte_pequena,
            texto,
            self.largura,
        );
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_APAGADO,
            self.janela.fonte_pequena,
        );
        self.y += altura + self.px(4);
    }

    #[allow(dead_code)]
    pub(crate) fn rotulo_fundo_apagado(&mut self, texto: &str) {
        let altura = medir_altura_texto(
            self.janela.hwnd,
            self.janela.fonte_pequena,
            texto,
            self.largura,
        );
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            ID_ROTULO_FUNDO,
            self.janela.fonte_pequena,
        );
        self.y += altura + self.px(2);
    }

    pub(crate) fn rotulo_aviso_caixa(&mut self, texto: &str) {
        let pad_x = self.px(10);
        let pad_y = self.px(7);
        let larg_texto = (self.largura - pad_x * 2).max(self.px(80));
        let h_texto =
            medir_altura_texto(self.janela.hwnd, self.janela.fonte_normal, texto, larg_texto);
        let h_caixa = h_texto + pad_y * 2;
        self.paineis.push(PainelVisual {
            rect: RECT {
                left: self.x,
                top: self.y,
                right: self.x + self.largura,
                bottom: self.y + h_caixa,
            },
            tipo: TipoPainel::Aviso,
        });
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x + pad_x,
            self.y + pad_y,
            larg_texto,
            h_texto,
            ID_ROTULO_AVISO_INTERNO,
            self.janela.fonte_normal,
        );
        self.y += h_caixa + self.px(6);
    }

    pub(crate) fn rotulo_vazio_caixa(&mut self, texto: &str) {
        let pad_y = self.px(16);
        let h_texto =
            medir_altura_texto(self.janela.hwnd, self.janela.fonte_normal, texto, self.largura - self.px(24));
        let h_caixa = h_texto + pad_y * 2;
        self.paineis.push(PainelVisual {
            rect: RECT {
                left: self.x,
                top: self.y,
                right: self.x + self.largura,
                bottom: self.y + h_caixa,
            },
            tipo: TipoPainel::Interno,
        });
        self.criar(
            "STATIC",
            texto,
            SS_LEFT | 0x0001, // SS_CENTER
            self.x + self.px(12),
            self.y + pad_y,
            (self.largura - self.px(24)).max(self.px(80)),
            h_texto,
            ID_ROTULO_INTERNO,
            self.janela.fonte_normal,
        );
        self.y += h_caixa + self.px(6);
    }

    pub(crate) fn largura_rotulo(&self, texto: &str) -> i32 {
        medir_largura_texto(self.janela.hwnd, self.janela.fonte_normal, texto) + self.px(4)
    }

    pub(crate) fn largura_botao(&self, texto: &str) -> i32 {
        (medir_largura_texto(self.janela.hwnd, self.janela.fonte_medium, texto) + self.px(24))
            .max(self.px(64))
            .min(self.largura)
    }

    pub(crate) fn rotulo_em(&mut self, texto: &str, x: i32, y: i32, largura: i32) -> HWND {
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            x,
            y + self.px(5),
            largura,
            self.px(19),
            ID_ROTULO_NORMAL,
            self.janela.fonte_medium,
        )
    }

    pub(crate) fn botao_estilizado(
        &mut self,
        texto: &str,
        id: i32,
        estilo: EstiloDesenho,
        x: i32,
        y: i32,
        largura_px: i32,
        altura_px: i32,
    ) -> HWND {
        self.janela.estilos_botoes.insert(id, estilo);
        self.criar(
            "BUTTON",
            texto,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            x,
            y,
            largura_px.min(self.largura),
            altura_px,
            id,
            self.janela.fonte_medium,
        )
    }

    pub(crate) fn botao(&mut self, texto: &str, id: i32, estilo: EstiloDesenho) -> HWND {
        let larg = self.largura_botao(texto);
        let alt = self.px(28);
        let hwnd = self.botao_estilizado(texto, id, estilo, self.x, self.y, larg, alt);
        self.y += alt + self.px(6);
        hwnd
    }

    /// Fileira de botões `sm` (altura 28px) com quebra automática limpa em 520×560.
    pub(crate) fn linha_botoes(&mut self, botoes: &[(&str, i32, EstiloDesenho)]) {
        let mut x = self.x;
        let limite = self.x + self.largura;
        let alt = self.px(28);
        let gap = self.px(6);
        let mut desenhou = false;
        for (texto, id, estilo) in botoes {
            let larg = self.largura_botao(texto);
            if desenhou && x + larg > limite {
                x = self.x;
                self.y += alt + gap;
            }
            self.botao_estilizado(texto, *id, *estilo, x, self.y, larg, alt);
            x += larg + gap;
            desenhou = true;
        }
        self.y += alt + self.px(6);
    }

    /// Checkbox owner-drawn pixel-exata (14×14px `#1f6feb`, texto `#e6edf3`, quebra multi-linha).
    pub(crate) fn caixa(&mut self, texto: &str, id: i32, marcada: bool) -> HWND {
        self.caixa_em(texto, id, marcada, self.x, self.largura, FundoControle::Superficie, true)
    }

    pub(crate) fn caixa_em(
        &mut self,
        texto: &str,
        id: i32,
        marcada: bool,
        x: i32,
        largura: i32,
        fundo: FundoControle,
        avancar_y: bool,
    ) -> HWND {
        let recuo_texto = self.px(22);
        let h_texto = medir_altura_texto(
            self.janela.hwnd,
            self.janela.fonte_normal,
            texto,
            (largura - recuo_texto).max(self.px(60)),
        );
        let alt = h_texto.max(self.px(22)) + self.px(2);
        self.janela
            .estilos_botoes
            .insert(id, EstiloDesenho::Caixa { fundo });
        self.janela.marcados_ui.insert(id, marcada);
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            x,
            self.y,
            largura,
            alt,
            id,
            self.janela.fonte_normal,
        );
        if avancar_y {
            self.y += alt + self.px(3);
        }
        hwnd
    }

    /// Radio owner-drawn pixel-exata (círculo `#1f6feb` + ponto interno, texto `#e6edf3`).
    pub(crate) fn radio(&mut self, texto: &str, id: i32, marcada: bool) -> HWND {
        let recuo_texto = self.px(22);
        let h_texto = medir_altura_texto(
            self.janela.hwnd,
            self.janela.fonte_normal,
            texto,
            (self.largura - recuo_texto).max(self.px(60)),
        );
        let alt = h_texto.max(self.px(22)) + self.px(2);
        self.janela.estilos_botoes.insert(
            id,
            EstiloDesenho::Radio {
                fundo: FundoControle::Superficie,
            },
        );
        self.janela.marcados_ui.insert(id, marcada);
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            alt,
            id,
            self.janela.fonte_normal,
        );
        self.y += alt + self.px(3);
        hwnd
    }

    pub(crate) fn combo_em(
        &mut self,
        id: i32,
        itens: &[String],
        selecionado: usize,
        x: i32,
        y: i32,
        largura_px: i32,
    ) -> HWND {
        let disponivel = (self.x + self.largura - x).max(self.px(80));
        let hwnd = self.criar(
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
            x,
            y,
            largura_px.min(disponivel),
            self.px(220),
            id,
            self.janela.fonte_normal,
        );
        for item in itens {
            let item_largo = largo(item);
            enviar(
                hwnd,
                0x0143, // CB_ADDSTRING
                WPARAM(0),
                LPARAM(item_largo.as_ptr() as isize),
            );
        }
        if !itens.is_empty() {
            definir_selecao_combo(hwnd, selecionado.min(itens.len() - 1) as i32);
        }
        hwnd
    }

    pub(crate) fn edit_em(&mut self, id: i32, texto: &str, x: i32, y: i32, largura_px: i32) -> HWND {
        let alt = self.px(28);
        let disponivel = (self.x + self.largura - x).max(self.px(54));
        self.criar(
            "EDIT",
            texto,
            ES_LEFT as u32 | ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
            x,
            y,
            largura_px.min(disponivel),
            alt,
            id,
            self.janela.fonte_normal,
        )
    }

    /// Lista mono (`Cascadia Mono` 11px) dentro de `#1b222c` (registro, limitados, válvula).
    pub(crate) fn lista_mono(&mut self, id: i32, altura_dp: i32) -> HWND {
        let alt = self.px(altura_dp);
        let hwnd = self.criar(
            "LISTBOX",
            "",
            LBS_NOTIFY as u32 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            alt,
            id,
            self.janela.fonte_mono,
        );
        self.y += alt + self.px(6);
        hwnd
    }

    /// Explicação com setinha fechada por padrão:
    /// chevron vetorial limpo, sem borda pesada, texto com quebra (nunca corta "Compartilhar perfil"!).
    pub(crate) fn explicacao(&mut self, chave: &str) {
        self.explicacao_com_texto(chave, None);
    }

    pub(crate) fn explicacao_com_texto(&mut self, chave: &str, texto_dinamico: Option<&str>) {
        let titulo = crate::textos::titulo_explicacao(chave).unwrap_or(chave);
        let aberta = self.janela.explicacoes_abertas.contains(chave);
        let id = self.prox_explicacao;
        self.prox_explicacao += 1;
        self.janela.mapa_ids[self.aba].insert(id, chave.to_string());
        let h_titulo = medir_altura_texto(
            self.janela.hwnd,
            self.janela.fonte_medium,
            titulo,
            (self.largura - self.px(24)).max(self.px(100)),
        )
        .max(self.px(22))
            + self.px(4);
        self.janela.estilos_botoes.insert(
            id,
            EstiloDesenho::Explicacao {
                aberta,
                fundo: FundoControle::Superficie,
                negrito: false,
            },
        );
        self.criar(
            "BUTTON",
            titulo,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            h_titulo,
            id,
            self.janela.fonte_medium,
        );
        self.y += h_titulo + self.px(1);
        if aberta {
            let corpo = match texto_dinamico {
                Some(t) => Some(t),
                None => EXPLICACOES
                    .iter()
                    .find(|(c, _)| *c == chave)
                    .map(|(_, t)| *t)
                    .filter(|t| !t.is_empty()),
            };
            if let Some(texto) = corpo {
                let recuo = self.px(20);
                let x_ant = self.x;
                let larg_ant = self.largura;
                self.x += recuo;
                self.largura = (larg_ant - recuo).max(self.px(100));
                self.rotulo_apagado(texto);
                self.x = x_ant;
                self.largura = larg_ant;
                self.espaco(3);
            }
        }
    }
}

/// Desenha linha de seta chevron vetorial (sem caractere Unicode falho em fontes antigas).
pub(crate) fn desenhar_chevron(hdc: windows::Win32::Graphics::Gdi::HDC, cx: i32, cy: i32, aberta: bool, cor: u32) {
    // SAFETY: HDC vivo durante WM_DRAWITEM.
    unsafe {
        let caneta = CreatePen(PS_SOLID, 2, COLORREF(cor));
        let antiga = SelectObject(hdc, caneta.into());
        if aberta {
            let _ = MoveToEx(hdc, cx - 4, cy - 2, None);
            let _ = LineTo(hdc, cx, cy + 2);
            let _ = LineTo(hdc, cx + 4, cy - 2);
        } else {
            let _ = MoveToEx(hdc, cx - 2, cy - 4, None);
            let _ = LineTo(hdc, cx + 2, cy);
            let _ = LineTo(hdc, cx - 2, cy + 4);
        }
        let _ = SelectObject(hdc, antiga);
        let _ = DeleteObject(caneta.into());
    }
}

/// Desenha check branco vetorial dentro do quadrado `#1f6feb`.
pub(crate) fn desenhar_check(hdc: windows::Win32::Graphics::Gdi::HDC, left: i32, top: i32, size: i32) {
    // SAFETY: HDC vivo durante WM_DRAWITEM.
    unsafe {
        let caneta = CreatePen(PS_SOLID, 2, COLORREF(COR_BRANCO));
        let antiga = SelectObject(hdc, caneta.into());
        let _ = MoveToEx(hdc, left + size / 5, top + size / 2, None);
        let _ = LineTo(hdc, left + (size * 42) / 100, top + (size * 72) / 100);
        let _ = LineTo(hdc, left + (size * 80) / 100, top + (size * 28) / 100);
        let _ = SelectObject(hdc, antiga);
        let _ = DeleteObject(caneta.into());
    }
}

/// Renderizador owner-drawn unificado (janela principal + diálogos modais).
/// Sempre seleciona a fonte real (`WM_GETFONT`) para evitar fonte bitmap gigante!
pub(crate) fn desenhar_controle_custom(
    desenho: &DRAWITEMSTRUCT,
    estilo: EstiloDesenho,
    marcado_ui: bool,
) {
    let estado = desenho.itemState.0;
    let pressionado = estado & 0x0001 != 0; // ODS_SELECTED
    let desativado = estado & 0x0004 != 0; // ODS_DISABLED
    let com_foco = estado & 0x0010 != 0; // ODS_FOCUS
    let sob_mouse = estado & 0x0040 != 0; // ODS_HOTLIGHT
    let texto = texto_controle(desenho.hwndItem);
    let hdc = desenho.hDC;
    let r = desenho.rcItem;
    let alt = (r.bottom - r.top).max(1);

    // SAFETY: HDC, HWND e RECT vivos durante WM_DRAWITEM.
    unsafe {
        let hfont_raw = enviar(desenho.hwndItem, WM_GETFONT, WPARAM(0), LPARAM(0)).0;
        let fonte_antiga = if hfont_raw != 0 {
            Some(SelectObject(hdc, HFONT(hfont_raw as *mut std::ffi::c_void).into()))
        } else {
            None
        };
        SetBkMode(hdc, TRANSPARENT);

        match estilo {
            EstiloDesenho::Aba { ativa } => {
                let p_ext = CreateSolidBrush(COLORREF(COR_FUNDO));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                if ativa || sob_mouse || pressionado {
                    let cor_bg = if ativa {
                        COR_SUPERFICIE
                    } else if pressionado {
                        COR_SUPERFICIE_ALT
                    } else {
                        COR_SUPERFICIE_HOVER
                    };
                    let cor_bd = if ativa { COR_BORDA } else { cor_bg };
                    let p = CreateSolidBrush(COLORREF(cor_bg));
                    let c = CreatePen(PS_SOLID, 1, COLORREF(cor_bd));
                    let pa = SelectObject(hdc, p.into());
                    let ca = SelectObject(hdc, c.into());
                    let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 8, 8);
                    let _ = SelectObject(hdc, pa);
                    let _ = SelectObject(hdc, ca);
                    let _ = DeleteObject(p.into());
                    let _ = DeleteObject(c.into());
                }
                if ativa {
                    let p_bar = CreateSolidBrush(COLORREF(COR_AZUL));
                    let bar = RECT {
                        left: r.left + 8,
                        top: r.bottom - 3,
                        right: r.right - 8,
                        bottom: r.bottom - 1,
                    };
                    FillRect(hdc, &bar, p_bar);
                    let _ = DeleteObject(p_bar.into());
                }
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 1, r.top + 1, r.right - 1, r.bottom - 1, 8, 8);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(
                    hdc,
                    COLORREF(if ativa || sob_mouse {
                        COR_TEXTO
                    } else {
                        COR_TEXTO_APAGADO
                    }),
                );
                let mut utf16 = largo(&texto);
                let mut rc = r;
                DrawTextW(hdc, &mut utf16, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }

            EstiloDesenho::Explicacao {
                aberta,
                fundo,
                negrito: _,
            } => {
                let bg = if pressionado || sob_mouse {
                    COR_SUPERFICIE_HOVER
                } else {
                    cor_do_fundo(fundo)
                };
                let p = CreateSolidBrush(COLORREF(bg));
                let p_ext = CreateSolidBrush(COLORREF(cor_do_fundo(fundo)));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());
                if pressionado || sob_mouse {
                    let c = CreatePen(PS_SOLID, 1, COLORREF(bg));
                    let pa = SelectObject(hdc, p.into());
                    let ca = SelectObject(hdc, c.into());
                    let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 6, 6);
                    let _ = SelectObject(hdc, pa);
                    let _ = SelectObject(hdc, ca);
                    let _ = DeleteObject(c.into());
                }
                let _ = DeleteObject(p.into());
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 1, r.top + 1, r.right - 1, r.bottom - 1, 6, 6);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                let cor_seta = if aberta { COR_AZUL } else { COR_TEXTO_APAGADO };
                desenhar_chevron(hdc, r.left + 9, r.top + alt / 2, aberta, cor_seta);
                SetTextColor(hdc, COLORREF(COR_TEXTO_SEC));
                let mut utf16 = largo(&texto);
                let mut rc = RECT {
                    left: r.left + 21,
                    top: r.top + 2,
                    right: r.right - 4,
                    bottom: r.bottom - 2,
                };
                DrawTextW(hdc, &mut utf16, &mut rc, DT_LEFT | DT_WORDBREAK | DT_VCENTER | DT_NOPREFIX);
            }

            EstiloDesenho::SetinhaLinha { aberta, fundo } => {
                let bg = if pressionado || sob_mouse {
                    COR_SUPERFICIE_HOVER
                } else {
                    cor_do_fundo(fundo)
                };
                let p = CreateSolidBrush(COLORREF(bg));
                FillRect(hdc, &r, p);
                let _ = DeleteObject(p.into());
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 1, r.top + 1, r.right - 1, r.bottom - 1, 5, 5);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                desenhar_chevron(
                    hdc,
                    r.left + (r.right - r.left) / 2,
                    r.top + alt / 2,
                    aberta,
                    if aberta { COR_AZUL } else { COR_TEXTO_APAGADO },
                );
            }

            EstiloDesenho::Caixa { fundo } => {
                let bg_pai = cor_do_fundo(fundo);
                let p_ext = CreateSolidBrush(COLORREF(bg_pai));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                let box_sz = 14;
                let bx = r.left + 1;
                let by = r.top + ((alt - box_sz) / 2).max(2).min(6);
                let (box_bg, box_bd) = if desativado {
                    if marcado_ui {
                        (COR_BORDA_FORTE, COR_BORDA_FORTE)
                    } else {
                        (COR_SUPERFICIE, COR_BORDA)
                    }
                } else if marcado_ui {
                    (COR_AZUL, COR_AZUL)
                } else if sob_mouse {
                    (COR_SUPERFICIE_HOVER, COR_FOCO)
                } else {
                    (COR_SUPERFICIE_ALT, COR_BORDA_FORTE)
                };
                let p = CreateSolidBrush(COLORREF(box_bg));
                let c = CreatePen(PS_SOLID, 1, COLORREF(box_bd));
                let pa = SelectObject(hdc, p.into());
                let ca = SelectObject(hdc, c.into());
                let _ = RoundRect(hdc, bx, by, bx + box_sz, by + box_sz, 4, 4);
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(p.into());
                let _ = DeleteObject(c.into());
                if marcado_ui {
                    desenhar_check(hdc, bx, by, box_sz);
                }
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 5, 5);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(
                    hdc,
                    COLORREF(if desativado {
                        COR_TEXTO_APAGADO
                    } else {
                        COR_TEXTO
                    }),
                );
                let mut utf16 = largo(&texto);
                let mut rc = RECT {
                    left: r.left + 22,
                    top: r.top + 1,
                    right: r.right - 2,
                    bottom: r.bottom - 1,
                };
                DrawTextW(hdc, &mut utf16, &mut rc, DT_LEFT | DT_WORDBREAK | DT_VCENTER | DT_NOPREFIX);
            }

            EstiloDesenho::Radio { fundo } => {
                let bg_pai = cor_do_fundo(fundo);
                let p_ext = CreateSolidBrush(COLORREF(bg_pai));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                let sz = 14;
                let rx = r.left + 1;
                let ry = r.top + ((alt - sz) / 2).max(2).min(6);
                let bd = if marcado_ui {
                    COR_AZUL
                } else if sob_mouse {
                    COR_FOCO
                } else {
                    COR_BORDA_FORTE
                };
                let p = CreateSolidBrush(COLORREF(COR_SUPERFICIE_ALT));
                let c = CreatePen(PS_SOLID, 2, COLORREF(bd));
                let pa = SelectObject(hdc, p.into());
                let ca = SelectObject(hdc, c.into());
                let _ = Ellipse(hdc, rx, ry, rx + sz, ry + sz);
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(p.into());
                let _ = DeleteObject(c.into());

                if marcado_ui {
                    let pd = CreateSolidBrush(COLORREF(COR_AZUL));
                    let cp = SelectObject(hdc, GetStockObject(NULL_PEN));
                    let pa = SelectObject(hdc, pd.into());
                    let _ = Ellipse(hdc, rx + 4, ry + 4, rx + sz - 4, ry + sz - 4);
                    let _ = SelectObject(hdc, pa);
                    let _ = SelectObject(hdc, cp);
                    let _ = DeleteObject(pd.into());
                }
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 5, 5);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(hdc, COLORREF(COR_TEXTO));
                let mut utf16 = largo(&texto);
                let mut rc = RECT {
                    left: r.left + 22,
                    top: r.top + 1,
                    right: r.right - 2,
                    bottom: r.bottom - 1,
                };
                DrawTextW(hdc, &mut utf16, &mut rc, DT_LEFT | DT_WORDBREAK | DT_VCENTER | DT_NOPREFIX);
            }

            EstiloDesenho::Heroi { ativo } => {
                let p_ext = CreateSolidBrush(COLORREF(COR_FUNDO));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                let (n, h, pr) = if ativo {
                    (COR_VERMELHO, COR_VERMELHO_HOVER, COR_VERMELHO_PRESSIONADO)
                } else {
                    (COR_AZUL, COR_AZUL_HOVER, COR_AZUL_PRESSIONADO)
                };
                let bg = if desativado {
                    COR_SUPERFICIE
                } else if pressionado {
                    pr
                } else if sob_mouse {
                    h
                } else {
                    n
                };
                let bd = if desativado { COR_BORDA } else { bg };
                let p = CreateSolidBrush(COLORREF(bg));
                let c = CreatePen(PS_SOLID, 1, COLORREF(bd));
                let pa = SelectObject(hdc, p.into());
                let ca = SelectObject(hdc, c.into());
                let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 8, 8);
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(p.into());
                let _ = DeleteObject(c.into());

                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 2, r.top + 2, r.right - 2, r.bottom - 2, 8, 8);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(
                    hdc,
                    COLORREF(if desativado { COR_TEXTO_APAGADO } else { COR_BRANCO }),
                );
                let mut utf16 = largo(&texto);
                let mut rc = r;
                DrawTextW(
                    hdc,
                    &mut utf16,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            EstiloDesenho::Primario => {
                let p_ext = CreateSolidBrush(COLORREF(COR_SUPERFICIE));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                let bg = if desativado {
                    COR_SUPERFICIE_ALT
                } else if pressionado {
                    COR_AZUL_PRESSIONADO
                } else if sob_mouse {
                    COR_AZUL_HOVER
                } else {
                    COR_AZUL
                };
                let bd = if desativado { COR_BORDA } else { bg };
                let p = CreateSolidBrush(COLORREF(bg));
                let c = CreatePen(PS_SOLID, 1, COLORREF(bd));
                let pa = SelectObject(hdc, p.into());
                let ca = SelectObject(hdc, c.into());
                let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 7, 7);
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(p.into());
                let _ = DeleteObject(c.into());
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 2, r.top + 2, r.right - 2, r.bottom - 2, 7, 7);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(
                    hdc,
                    COLORREF(if desativado { COR_TEXTO_APAGADO } else { COR_BRANCO }),
                );
                let mut utf16 = largo(&texto);
                let mut rc = r;
                DrawTextW(
                    hdc,
                    &mut utf16,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            EstiloDesenho::PerigoSuave => {
                let p_ext = CreateSolidBrush(COLORREF(COR_SUPERFICIE));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                let (bg, bd, fg) = if desativado {
                    (COR_SUPERFICIE, COR_BORDA, COR_TEXTO_APAGADO)
                } else if pressionado {
                    (COR_VERMELHO_PRESSIONADO, COR_VERMELHO, COR_BRANCO)
                } else if sob_mouse {
                    (COR_VERMELHO, COR_VERMELHO_HOVER, COR_BRANCO)
                } else {
                    (COR_PERIGO_FUNDO, COR_VERMELHO, COR_PERIGO_TEXTO)
                };
                let p = CreateSolidBrush(COLORREF(bg));
                let c = CreatePen(PS_SOLID, 1, COLORREF(bd));
                let pa = SelectObject(hdc, p.into());
                let ca = SelectObject(hdc, c.into());
                let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 7, 7);
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(p.into());
                let _ = DeleteObject(c.into());
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 2, r.top + 2, r.right - 2, r.bottom - 2, 7, 7);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(hdc, COLORREF(fg));
                let mut utf16 = largo(&texto);
                let mut rc = r;
                DrawTextW(
                    hdc,
                    &mut utf16,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            EstiloDesenho::Fantasma { fundo } => {
                let bg_pai = cor_do_fundo(fundo);
                let bg = if pressionado || sob_mouse {
                    COR_SUPERFICIE_HOVER
                } else {
                    bg_pai
                };
                let p_ext = CreateSolidBrush(COLORREF(bg_pai));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());
                if pressionado || sob_mouse {
                    let p = CreateSolidBrush(COLORREF(bg));
                    let c = CreatePen(PS_SOLID, 1, COLORREF(bg));
                    let pa = SelectObject(hdc, p.into());
                    let ca = SelectObject(hdc, c.into());
                    let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 7, 7);
                    let _ = SelectObject(hdc, pa);
                    let _ = SelectObject(hdc, ca);
                    let _ = DeleteObject(p.into());
                    let _ = DeleteObject(c.into());
                }
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 1, r.top + 1, r.right - 1, r.bottom - 1, 7, 7);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(
                    hdc,
                    COLORREF(if sob_mouse || pressionado {
                        COR_TEXTO
                    } else {
                        COR_TEXTO_SEC
                    }),
                );
                let mut utf16 = largo(&texto);
                let mut rc = r;
                DrawTextW(
                    hdc,
                    &mut utf16,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            EstiloDesenho::Secundario { fundo } => {
                let p_ext = CreateSolidBrush(COLORREF(cor_do_fundo(fundo)));
                FillRect(hdc, &r, p_ext);
                let _ = DeleteObject(p_ext.into());

                let (bg, bd) = if desativado {
                    (COR_SUPERFICIE, COR_BORDA)
                } else if pressionado {
                    (COR_SUPERFICIE_HOVER, COR_BORDA_FORTE)
                } else if sob_mouse {
                    (COR_SUPERFICIE_HOVER, COR_FOCO)
                } else {
                    (COR_SUPERFICIE_ALT, COR_BORDA_FORTE)
                };
                let p = CreateSolidBrush(COLORREF(bg));
                let c = CreatePen(PS_SOLID, 1, COLORREF(bd));
                let pa = SelectObject(hdc, p.into());
                let ca = SelectObject(hdc, c.into());
                let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, 7, 7);
                let _ = SelectObject(hdc, pa);
                let _ = SelectObject(hdc, ca);
                let _ = DeleteObject(p.into());
                let _ = DeleteObject(c.into());
                if com_foco {
                    let c = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
                    let ca = SelectObject(hdc, c.into());
                    let ba = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    let _ = RoundRect(hdc, r.left + 2, r.top + 2, r.right - 2, r.bottom - 2, 7, 7);
                    let _ = SelectObject(hdc, ca);
                    let _ = SelectObject(hdc, ba);
                    let _ = DeleteObject(c.into());
                }
                SetTextColor(
                    hdc,
                    COLORREF(if desativado {
                        COR_TEXTO_APAGADO
                    } else {
                        COR_TEXTO
                    }),
                );
                let mut utf16 = largo(&texto);
                let mut rc = r;
                DrawTextW(
                    hdc,
                    &mut utf16,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }
        }

        if let Some(antiga) = fonte_antiga {
            let _ = SelectObject(hdc, antiga);
        }
    }
}

/// Desenho de botões de diálogo modal (sem mapa de estilos da janela principal).
pub(crate) fn desenhar_botao_dialogo(desenho: &DRAWITEMSTRUCT) {
    let id = desenho.CtlID as i32;
    let texto = texto_controle(desenho.hwndItem);
    let estilo = if id == 0 && (texto.starts_with("Excluir") || texto.starts_with("Limpar") || texto.starts_with("Desinstalar")) {
        EstiloDesenho::PerigoSuave
    } else if id == 0 {
        EstiloDesenho::Primario
    } else if id == 2 {
        EstiloDesenho::Fantasma {
            fundo: FundoControle::Superficie,
        }
    } else {
        EstiloDesenho::Secundario {
            fundo: FundoControle::Superficie,
        }
    };
    desenhar_controle_custom(desenho, estilo, false);
}
