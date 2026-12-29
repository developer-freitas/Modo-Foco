//! Controles Win32: cores, fontes, helpers e o construtor de página.

use super::*;

/// SendMessageW da crate 0.61 pede Option; aqui fica a forma curta.
pub(crate) fn enviar(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: quem chama garante controle vivo e parâmetros da mensagem.
    unsafe { SendMessageW(hwnd, msg, Some(wparam), Some(lparam)) }
}

pub(crate) static ICONE_BYTES: &[u8] = include_bytes!("../../resources/modo_foco.ico");

pub(crate) fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn pcwstr(texto: &[u16]) -> PCWSTR {
    PCWSTR(texto.as_ptr())
}

/// Ícone real do aplicativo embutido no executável (32x32 do .ico).
pub(crate) fn icone_aplicativo() -> Option<HICON> {
    // Procura a entrada 32x32 do ICO e cria o HICON dela.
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
    // Buffer alinhado em DWORD, como a documentação pede.
    let mut alinhado = vec![0u32; dados.len().div_ceil(4)];
    // SAFETY: copia os bytes da entrada para o buffer alinhado.
    unsafe {
        std::ptr::copy_nonoverlapping(
            dados.as_ptr(),
            alinhado.as_mut_ptr().cast::<u8>(),
            dados.len(),
        );
    }
    let bytes_alinhados =
        // SAFETY: fatia sobre o buffer alinhado vivo.
        unsafe { std::slice::from_raw_parts(alinhado.as_ptr().cast::<u8>(), dados.len()) };
    // SAFETY: entrada válida do .ico embutido, alinhada.
    let icone = unsafe {
        CreateIconFromResourceEx(
            bytes_alinhados,
            true,
            0x0003_0000,
            32,
            32,
            Default::default(),
        )
    };
    icone.ok()
}

pub(crate) fn fonte(tamanho: i32, negrito: bool) -> HFONT {
    let nome = largo("Segoe UI Variable Text");
    // SAFETY: nome UTF-16 vivo durante a chamada; fonte nova do chamador.
    unsafe {
        CreateFontW(
            -tamanho,
            0,
            0,
            0,
            if negrito { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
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

pub(crate) fn marcado(hwnd: HWND) -> bool {
    enviar(hwnd, 0x00F0, WPARAM(0), LPARAM(0)).0 != 0 // BM_GETCHECK
}

pub(crate) fn definir_marcado(hwnd: HWND, valor: bool) {
    enviar(
        hwnd,
        0x00F1, // BM_SETCHECK
        WPARAM(if valor { 1 } else { 0 }),
        LPARAM(0),
    );
}

pub(crate) fn selecao_combo(hwnd: HWND) -> i32 {
    enviar(hwnd, 0x0147, WPARAM(0), LPARAM(0)).0 as i32 // CB_GETCURSEL
}

pub(crate) fn definir_selecao_combo(hwnd: HWND, indice: i32) {
    enviar(hwnd, 0x014E, WPARAM(indice as usize), LPARAM(0)); // CB_SETCURSEL
}

pub(crate) fn lista_limpar(hwnd: HWND) {
    enviar(hwnd, 0x0184, WPARAM(0), LPARAM(0)); // LB_RESETCONTENT
}

pub(crate) fn lista_adicionar(hwnd: HWND, texto: &str) {
    let texto_largo = largo(texto);
    // SAFETY: controle vivo; texto vivo durante a chamada.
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
    // Rola para o fim (registro mais novo embaixo).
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


impl<'a> Construtor<'a> {
    pub(crate) fn px(&self, valor: i32) -> i32 {
        self.janela.px(valor)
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
                Some(self.janela.hwnd),
                Some(HMENU(id as isize as *mut std::ffi::c_void)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        if !hwnd.is_invalid() {
            // SAFETY: controle recém-criado.
            enviar(hwnd, WM_SETFONT, WPARAM(fonte.0 as usize), LPARAM(1));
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

    pub(crate) fn titulo(&mut self, texto: &str) {
        let altura = self.px(34);
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            -1,
            self.janela.fonte_titulo,
        );
        self.y += altura;
    }

    pub(crate) fn rotulo(&mut self, texto: &str) {
        self.rotulo_altura(texto, altura_texto(texto, self.largura, self.janela.escala));
    }

    pub(crate) fn rotulo_altura(&mut self, texto: &str, altura: i32) {
        self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            self.x,
            self.y,
            self.largura,
            altura,
            -1,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(4);
    }

    pub(crate) fn rotulo_em(&mut self, texto: &str, x: i32, largura: i32) -> HWND {
        let altura = self.px(22);
        let hwnd = self.criar(
            "STATIC",
            texto,
            SS_LEFT,
            x,
            self.y,
            largura,
            altura,
            -1,
            self.janela.fonte_normal,
        );
        hwnd
    }

    pub(crate) fn botao(&mut self, texto: &str, id: i32, largura: i32) -> HWND {
        let altura = self.px(32);
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.px(largura),
            altura,
            id,
            self.janela.fonte_normal,
        );
        self.y += altura + self.px(6);
        hwnd
    }

    pub(crate) fn botao_em(&mut self, texto: &str, id: i32, x: i32, largura: i32) -> HWND {
        let altura = self.px(32);
        self.criar(
            "BUTTON",
            texto,
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            x,
            self.y,
            self.px(largura),
            altura,
            id,
            self.janela.fonte_normal,
        )
    }

    pub(crate) fn caixa(&mut self, texto: &str, id: i32, marcada: bool) -> HWND {
        let altura = self.px(24);
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            altura,
            id,
            self.janela.fonte_normal,
        );
        definir_marcado(hwnd, marcada);
        self.y += altura + self.px(2);
        hwnd
    }

    pub(crate) fn radio(&mut self, texto: &str, id: i32, marcada: bool, primeiro: bool) -> HWND {
        let altura = self.px(24);
        let grupo = if primeiro { 0x0002_0000 } else { 0 }; // WS_GROUP
        let hwnd = self.criar(
            "BUTTON",
            texto,
            BS_AUTORADIOBUTTON as u32 | WS_TABSTOP.0 | grupo,
            self.x,
            self.y,
            self.largura,
            altura,
            id,
            self.janela.fonte_normal,
        );
        definir_marcado(hwnd, marcada);
        self.y += altura + self.px(2);
        hwnd
    }


    pub(crate) fn combo_em(
        &mut self,
        id: i32,
        itens: &[String],
        selecionado: usize,
        x: i32,
        largura: i32,
    ) -> HWND {
        let hwnd = self.criar(
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
            x,
            self.y,
            self.px(largura),
            self.px(220),
            id,
            self.janela.fonte_normal,
        );
        for item in itens {
            let item_largo = largo(item);
            // SAFETY: combo vivo; texto vivo durante a chamada.
            enviar(
                    hwnd,
                    0x0143,
                    WPARAM(0),
                    LPARAM(item_largo.as_ptr() as isize),
                );
        }
        if !itens.is_empty() {
            definir_selecao_combo(hwnd, selecionado.min(itens.len() - 1) as i32);
        }
        hwnd
    }


    pub(crate) fn edit_em(&mut self, id: i32, texto: &str, x: i32, largura: i32) -> HWND {
        let altura = self.px(28);
        self.criar(
            "EDIT",
            texto,
            ES_LEFT as u32 | ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
            x,
            self.y,
            self.px(largura),
            altura,
            id,
            self.janela.fonte_normal,
        )
    }

    pub(crate) fn lista(&mut self, id: i32, altura: i32) -> HWND {
        let altura_px = self.px(altura);
        let hwnd = self.criar(
            "LISTBOX",
            "",
            LBS_NOTIFY as u32 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura,
            altura_px,
            id,
            self.janela.fonte_normal,
        );
        self.y += altura_px + self.px(6);
        hwnd
    }

    /// Explicação com setinha: fechada mostra só título; aberta desce
    /// o texto um pouco para dentro. Controle nunca some junto.
    pub(crate) fn explicacao(&mut self, chave: &str) {
        let titulo = crate::textos::titulo_explicacao(chave).unwrap_or(chave);
        let aberta = self.janela.explicacoes_abertas.contains(chave);
        let id = ID_EXPLICACAO_BASE + self.janela.mapa_ids[self.aba].len() as i32;
        self.janela.mapa_ids[self.aba].insert(id, chave.to_string());
        let altura = self.px(24);
        self.criar(
            "BUTTON",
            &format!("{} {titulo}", setinha_explicacao(aberta)),
            BS_OWNERDRAW as u32 | WS_TABSTOP.0,
            self.x,
            self.y,
            self.largura.min(self.px(420)),
            altura,
            id,
            self.janela.fonte_negrito,
        );
        self.y += altura + self.px(2);
        if aberta {
            if let Some((_, texto)) = EXPLICACOES.iter().find(|(c, _)| *c == chave) {
                let x_antigo = self.x;
                let largura_antiga = self.largura;
                self.x += self.px(18);
                self.largura -= self.px(18);
                self.rotulo(texto);
                self.x = x_antigo;
                self.largura = largura_antiga;
            }
        }
    }

    pub(crate) fn linha_botoes(&mut self, botoes: &[(&str, i32, i32)]) {
        let mut x = self.x;
        for (texto, id, largura) in botoes {
            self.botao_em(texto, *id, x, *largura);
            x += self.px(largura + 6);
        }
        self.y += self.px(36);
    }
}

/// Altura estimada de texto quebrado na largura dada.
pub(crate) fn altura_texto(texto: &str, largura_px: i32, escala: f32) -> i32 {
    let caracteres_por_linha = ((largura_px as f32 / escala) / 7.0).max(20.0) as usize;
    let mut linhas = 0usize;
    for paragrafo in texto.split('\n') {
        let tamanho = paragrafo.chars().count();
        linhas += (tamanho / caracteres_por_linha.max(1)).max(1)
            + if tamanho % caracteres_por_linha.max(1) > 0 {
                1
            } else {
                0
            };
    }
    ((linhas.max(1) as f32 * 19.0 + 4.0) * escala) as i32
}

/// Botões desenhados à mão com a roupa do protótipo: superfície em
/// camada, canto arredondado discreto, estados de passar o mouse,
/// pressionado, desativado e anel de foco de teclado visível.
/// Azul só na ação principal, vermelho só em DESATIVAR e perigo.
pub(crate) fn desenhar_botao(desenho: &DRAWITEMSTRUCT) {
    use windows::Win32::Graphics::Gdi::{
        CreatePen, DrawTextW, FillRect, RoundRect, SelectObject, SetBkMode,
        DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PS_SOLID,
    };
    // ODS_SELECTED, ODS_DISABLED, ODS_FOCUS, ODS_HOTLIGHT.
    let estado = desenho.itemState.0;
    let pressionado = estado & 0x0001 != 0;
    let desativado = estado & 0x0004 != 0;
    let com_foco = estado & 0x0010 != 0;
    let sob_mouse = estado & 0x0040 != 0;
    let id = desenho.CtlID as i32;
    let texto = texto_controle(desenho.hwndItem);
    let (fundo, borda, cor_texto, esquerda) = if id == ID_TOGGLE {
        // Azul desativado, vermelho ativo: lido do texto do botão.
        let (normal, hover, apertado) = if texto.starts_with("DESATIVAR") {
            (COR_VERMELHO, COR_VERMELHO_HOVER, COR_VERMELHO_PRESSIONADO)
        } else {
            (COR_AZUL, COR_AZUL_HOVER, COR_AZUL_PRESSIONADO)
        };
        let cor = if pressionado {
            apertado
        } else if sob_mouse {
            hover
        } else {
            normal
        };
        (cor, cor, 0x00ff_ffff, false)
    } else if id == ID_CFG_LIMPAR || id == ID_CFG_DESINSTALAR {
        let cor = if pressionado || sob_mouse {
            COR_VERMELHO_PRESSIONADO
        } else {
            COR_PERIGO_FUNDO
        };
        (cor, COR_VERMELHO, COR_PERIGO_TEXTO, false)
    } else if id == ID_CARTAO_1 {
        let cor = if pressionado {
            COR_AZUL_PRESSIONADO
        } else if sob_mouse {
            COR_AZUL_HOVER
        } else {
            COR_AZUL
        };
        (cor, cor, 0x00ff_ffff, false)
    } else {
        // Botão comum, explicação e setinha: superfície neutra.
        let cor = if pressionado || sob_mouse {
            COR_SUPERFICIE_HOVER
        } else {
            COR_SUPERFICIE_ALT
        };
        let esquerda = id >= ID_EXPLICACAO_BASE;
        (cor, COR_BORDA, COR_TEXTO, esquerda)
    };
    let (fundo, cor_texto) = if desativado {
        (COR_SUPERFICIE, COR_TEXTO_APAGADO)
    } else {
        (fundo, cor_texto)
    };
    // SAFETY: HDC e retângulo vivos da mensagem WM_DRAWITEM.
    unsafe {
        // Cantos fora do arredondado voltam ao fundo da janela.
        let pincel_fundo = CreateSolidBrush(COLORREF(COR_FUNDO));
        FillRect(desenho.hDC, &desenho.rcItem, pincel_fundo);
        let _ = DeleteObject(pincel_fundo.into());
        let pincel = CreateSolidBrush(COLORREF(fundo));
        let caneta = CreatePen(PS_SOLID, 1, COLORREF(borda));
        let pincel_antigo = SelectObject(desenho.hDC, pincel.into());
        let caneta_antiga = SelectObject(desenho.hDC, caneta.into());
        let raio = ((desenho.rcItem.bottom - desenho.rcItem.top) / 4).clamp(6, 16);
        let _ = RoundRect(
            desenho.hDC,
            desenho.rcItem.left,
            desenho.rcItem.top,
            desenho.rcItem.right,
            desenho.rcItem.bottom,
            raio,
            raio,
        );
        if com_foco {
            // Anel de foco por dentro, sem depender só de cor do fundo.
            let caneta_foco = CreatePen(PS_SOLID, 2, COLORREF(COR_FOCO));
            let _ = SelectObject(desenho.hDC, caneta_foco.into());
            let pincel_nulo = windows::Win32::Graphics::Gdi::GetStockObject(
                windows::Win32::Graphics::Gdi::NULL_BRUSH,
            );
            let _ = SelectObject(desenho.hDC, pincel_nulo);
            let _ = RoundRect(
                desenho.hDC,
                desenho.rcItem.left + 2,
                desenho.rcItem.top + 2,
                desenho.rcItem.right - 2,
                desenho.rcItem.bottom - 2,
                raio,
                raio,
            );
            let _ = DeleteObject(caneta_foco.into());
        }
        let _ = SelectObject(desenho.hDC, pincel_antigo);
        let _ = SelectObject(desenho.hDC, caneta_antiga);
        let _ = DeleteObject(pincel.into());
        let _ = DeleteObject(caneta.into());
        SetTextColor(desenho.hDC, COLORREF(cor_texto));
        SetBkMode(desenho.hDC, TRANSPARENT);
        let mut texto_largo = largo(&texto);
        let mut rect = desenho.rcItem;
        if esquerda {
            rect.left += 10;
        }
        DrawTextW(
            desenho.hDC,
            &mut texto_largo,
            &mut rect,
            if esquerda { DT_LEFT } else { DT_CENTER } | DT_VCENTER | DT_SINGLELINE,
        );
    }
}
