//! Primitivas de desenho: duplo buffer (DIB 32 bits), fontes em escala de
//! DPI, texto com quebra medida com a fonte real, cantos arredondados,
//! setinhas/caixinhas/botões no mesmo estilo vetorial, barra de rolagem.
//!
//! Tudo em GDI puro: sem WebView2, sem DirectWrite, sem dependência fora
//! da crate `windows`. O texto é medido (`DrawTextW DT_CALCRECT`) com a
//! mesma fonte com que é desenhado, então nada é cortado por chute.

use super::*;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, DeleteDC, DrawTextW, FillRect,
    GetStockObject, GetTextFaceW, IntersectClipRect, LineTo, MoveToEx, Polygon, RoundRect,
    SelectObject, SetBkMode, SetTextColor, BLACK_PEN, NULL_BRUSH, SRCCOPY, SYSTEM_FONT,
    BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CALCRECT,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_TOP, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE, HBITMAP, PS_SOLID,
    TRANSPARENT,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fonte {
    /// 20 pt negrito (cabeçalho "MODO FOCO").
    Display,
    /// 14 pt negrito (título da aba, título do cartão).
    Titulo,
    /// 12 pt (estado, pergunta do atalho).
    Doze,
    /// 11 pt negrito (seção, botão de destaque).
    OnzeNegrito,
    /// 11 pt (Ajuda).
    Onze,
    /// 10 pt negrito (título de explicação, rótulo de aba ativa).
    DezNegrito,
    /// 10 pt (corpo).
    Dez,
    /// 9 pt negrito (aba, saudação do cartão).
    NoveNegrito,
    /// 9 pt (metadados).
    Nove,
    /// Consolas 9 (registro da aba Foco).
    Mono9,
    /// Consolas 10 (listas do limitador e da válvula).
    Mono10,
}

impl Fonte {
    pub(crate) fn pontos(self) -> i32 {
        match self {
            Fonte::Display => 20,
            Fonte::Titulo => 14,
            Fonte::Doze => 12,
            Fonte::OnzeNegrito | Fonte::Onze => 11,
            Fonte::DezNegrito | Fonte::Dez => 10,
            Fonte::NoveNegrito | Fonte::Nove => 9,
            Fonte::Mono9 => 9,
            Fonte::Mono10 => 10,
        }
    }
    pub(crate) fn negrito(self) -> bool {
        matches!(
            self,
            Fonte::Display
                | Fonte::Titulo
                | Fonte::OnzeNegrito
                | Fonte::DezNegrito
                | Fonte::NoveNegrito
        )
    }
}

/// Fontes criadas na escala atual. A família de título/texto é
/// escolhida na criação: "Segoe UI Variable Display/Text" quando o
/// Windows tem, senão "Segoe UI".
pub(crate) struct Fontes {
    pub(crate) escala: f32,
    fonte: [HFONT; 11],
}

impl Fontes {
    pub(crate) fn criar(escala: f32, hdc: HDC) -> Fontes {
        let familia_texto = familia_disponivel(hdc, FAMILIA_TEXTO, FAMILIA_RESERVA);
        let familia_titulo = familia_disponivel(hdc, FAMILIA_TITULO, &familia_texto);
        let lista = [
            Fonte::Display,
            Fonte::Titulo,
            Fonte::Doze,
            Fonte::OnzeNegrito,
            Fonte::Onze,
            Fonte::DezNegrito,
            Fonte::Dez,
            Fonte::NoveNegrito,
            Fonte::Nove,
            Fonte::Mono9,
            Fonte::Mono10,
        ];
        let mut fonte = [HFONT::default(); 11];
        for (i, f) in lista.iter().enumerate() {
            let familia = match f {
                Fonte::Mono9 | Fonte::Mono10 => FAMILIA_MONO,
                Fonte::Display | Fonte::Titulo => familia_titulo.as_str(),
                _ => familia_texto.as_str(),
            };
            fonte[i] = criar_fonte(escala, hdc, *f, familia);
        }
        Fontes { escala, fonte }
    }

    pub(crate) fn pegar(&self, fonte: Fonte) -> HFONT {
        self.fonte[indice_fonte(fonte)]
    }

    pub(crate) fn destruir(&mut self) {
        for f in &mut self.fonte {
            if !f.is_invalid() {
                unsafe {
                    let _ = DeleteObject((*f).into());
                }
                *f = HFONT::default();
            }
        }
    }
}

fn indice_fonte(fonte: Fonte) -> usize {
    match fonte {
        Fonte::Display => 0,
        Fonte::Titulo => 1,
        Fonte::Doze => 2,
        Fonte::OnzeNegrito => 3,
        Fonte::Onze => 4,
        Fonte::DezNegrito => 5,
        Fonte::Dez => 6,
        Fonte::NoveNegrito => 7,
        Fonte::Nove => 8,
        Fonte::Mono9 => 9,
        Fonte::Mono10 => 10,
    }
}

/// Confere se a família existe de verdade: cria a fonte, seleciona num DC
/// e lê o nome real (GetTextFaceW). Família que não existe é substituída
/// pelo Windows, e o nome devolvido trai a troca.
fn familia_disponivel(hdc: HDC, candidata: &str, reserva: &str) -> String {
    unsafe {
        let hfont = criar_fonte(1.0, hdc, Fonte::Dez, candidata);
        let antiga = SelectObject(hdc, hfont.into());
        let mut nome = [0u16; 64];
        let n = GetTextFaceW(hdc, Some(&mut nome));
        SelectObject(hdc, antiga);
        let _ = DeleteObject(hfont.into());
        let texto: String = String::from_utf16_lossy(&nome[..n.max(0) as usize]);
        if texto.eq_ignore_ascii_case(candidata) {
            candidata.to_string()
        } else {
            reserva.to_string()
        }
    }
}

/// Fonte GDI: altura em pixels pela escala (pontos * dpi / 72), peso
/// negrito quando pedido. Qualidade ClearType, que o DIB aceita.
pub(crate) fn criar_fonte(escala: f32, _hdc: HDC, fonte: Fonte, familia: &str) -> HFONT {
    let dpi = (96.0 * escala).round() as i32;
    let altura = -((fonte.pontos() as i64 * dpi as i64 + 36) / 72) as i32;
    let peso = if fonte.negrito() { 700 } else { 400 };
    let nome = largo(familia);
    unsafe {
        CreateFontW(
            altura,
            0,
            0,
            0,
            peso,
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::DEFAULT_CHARSET,
            windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS,
            windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            pcwstr(&nome),
        )
    }
}

/// Duplo buffer da janela: DIB 32 bits top-down do tamanho da área
/// cliente, redesenhado só quando algo muda.
pub(crate) struct Tela {
    pub(crate) hdc: HDC,
    bmp: HBITMAP,
    /// Bitmap que o DC tinha ao nascer: volta para ele antes de
    /// apagar o nosso, senão o DeleteObject falha (objeto ainda
    /// selecionado) e cada combo/diálogo vazava bitmap e fonte.
    bmp_original: windows::Win32::Graphics::Gdi::HGDIOBJ,
    pub(crate) largura: i32,
    pub(crate) altura: i32,
    pub(crate) bits: *mut u32,
    pub(crate) fonte_atual: Option<usize>,
    pub(crate) fontes: Fontes,
    /// DIB/DC nasceram de verdade. Falha aqui desativa o desenho
    /// com seguranca (fundo da classe aparece), nunca desenha em
    /// bitmap invalido.
    pub(crate) valida: bool,
}

impl Drop for Tela {
    fn drop(&mut self) {
        self.destruir();
    }
}

impl Tela {
    pub(crate) fn nova(largura: i32, altura: i32, escala: f32, hdc_tela: HDC) -> Tela {
        unsafe {
            let hdc = CreateCompatibleDC(Some(hdc_tela));
            let (bmp, bits) = if hdc.is_invalid() {
                (HBITMAP::default(), std::ptr::null_mut())
            } else {
                criar_dib(hdc, largura.max(1), altura.max(1))
            };
            let valida = !hdc.is_invalid() && !bmp.is_invalid() && !bits.is_null();
            let bmp_original = if valida {
                SelectObject(hdc, bmp.into())
            } else {
                Default::default()
            };
            let fontes = Fontes::criar(escala, hdc);
            Tela {
                hdc,
                bmp,
                bmp_original,
                largura,
                altura,
                bits,
                fonte_atual: None,
                fontes,
                valida,
            }
        }
    }

    pub(crate) fn redimensionar(&mut self, largura: i32, altura: i32) {
        if largura == self.largura && altura == self.altura && self.valida {
            return;
        }
        if self.hdc.is_invalid() {
            self.valida = false;
            return;
        }
        unsafe {
            // Novo DIB primeiro: se falhar, o antigo continua
            // selecionado e desenhando (antes o antigo era apagado
            // e o desenho seguia em bitmap invalido).
            let (bmp, bits) = criar_dib(self.hdc, largura.max(1), altura.max(1));
            if bmp.is_invalid() || bits.is_null() {
                if !bmp.is_invalid() {
                    let _ = DeleteObject(bmp.into());
                }
                return;
            }
            SelectObject(self.hdc, bmp.into());
            if !self.bmp.is_invalid() {
                let _ = DeleteObject(self.bmp.into());
            }
            self.bmp = bmp;
            self.bits = bits;
            self.largura = largura;
            self.altura = altura;
            self.valida = true;
        }
    }

    pub(crate) fn destruir(&mut self) {
        // Deseleciona tudo antes de apagar: DeleteObject de objeto
        // ainda selecionado no DC falha em silêncio e vaza o handle
        // (era um bitmap + uma fonte por combo/diálogo aberto).
        // Idempotente: chamar duas vezes não apaga duas vezes.
        unsafe {
            if !self.hdc.is_invalid() {
                SelectObject(self.hdc, GetStockObject(SYSTEM_FONT));
                SelectObject(self.hdc, GetStockObject(BLACK_PEN));
                SelectObject(self.hdc, GetStockObject(NULL_BRUSH));
                if !self.bmp_original.is_invalid() {
                    SelectObject(self.hdc, self.bmp_original);
                }
            }
        }
        self.fontes.destruir();
        unsafe {
            if !self.bmp.is_invalid() {
                let _ = DeleteObject(self.bmp.into());
                self.bmp = HBITMAP::default();
            }
            if !self.hdc.is_invalid() {
                let _ = DeleteDC(self.hdc);
                self.hdc = HDC::default();
            }
        }
        self.bits = std::ptr::null_mut();
        self.fonte_atual = None;
    }

    /// Limpa com a cor de fundo (escrita direta no DIB: mais rápido).
    pub(crate) fn limpar(&mut self, cor: u32) {
        // FillRect em vez de escrever direto nos bits do DIB: sem
        // ponteiro cru, sem depender de largura/altura baterem com o DIB.
        let r = RECT { left: 0, top: 0, right: self.largura, bottom: self.altura };
        self.retangulo(r, cor);
    }

    /// Copia o buffer para a tela.
    pub(crate) fn apresentar(&self, hdc_tela: HDC) -> bool {
        if !self.valida {
            return false;
        }
        unsafe {
            BitBlt(
                hdc_tela,
                0,
                0,
                self.largura,
                self.altura,
                Some(self.hdc),
                0,
                0,
                SRCCOPY,
            )
            .is_ok()
        }
    }

    pub(crate) fn fonte(&mut self, fonte: Fonte) -> HFONT {
        let indice = indice_fonte(fonte);
        if self.fonte_atual != Some(indice) {
            let h = self.fontes.pegar(fonte);
            unsafe {
                SelectObject(self.hdc, h.into());
            }
            self.fonte_atual = Some(indice);
        }
        self.fontes.pegar(fonte)
    }

    pub(crate) fn cor_texto(&mut self, cor: u32) {
        unsafe {
            SetTextColor(self.hdc, COLORREF(cor));
            SetBkMode(self.hdc, TRANSPARENT);
        }
    }

    /// Retângulo preenchido (sem borda).
    pub(crate) fn retangulo(&mut self, r: RECT, cor: u32) {
        unsafe {
            let pincel = CreateSolidBrush(COLORREF(cor));
            FillRect(self.hdc, &r, pincel);
            let _ = DeleteObject(pincel.into());
        }
    }

    /// Retângulo preenchido com cantos arredondados (raio em px lógicos).
    pub(crate) fn arredondado(&mut self, r: RECT, cor: u32, raio: i32) {
        if r.right - r.left <= 0 || r.bottom - r.top <= 0 {
            return;
        }
        unsafe {
            let pincel = CreateSolidBrush(COLORREF(cor));
            let caneta = CreatePen(PS_SOLID, 1, COLORREF(cor));
            let pincel_antigo = SelectObject(self.hdc, pincel.into());
            let caneta_antiga = SelectObject(self.hdc, caneta.into());
            let _ = RoundRect(
                self.hdc,
                r.left,
                r.top,
                r.right + 1,
                r.bottom + 1,
                raio * 2 + 1,
                raio * 2 + 1,
            );
            SelectObject(self.hdc, pincel_antigo);
            SelectObject(self.hdc, caneta_antiga);
            let _ = DeleteObject(pincel.into());
            let _ = DeleteObject(caneta.into());
        }
    }

    /// Contorno arredondado de 1 px.
    pub(crate) fn contorno(&mut self, r: RECT, cor: u32, raio: i32) {
        if r.right - r.left <= 0 || r.bottom - r.top <= 0 {
            return;
        }
        unsafe {
            let caneta = CreatePen(PS_SOLID, 1, COLORREF(cor));
            let caneta_antiga = SelectObject(self.hdc, caneta.into());
            let vazio = GetStockObject(NULL_BRUSH);
            let pincel_antigo = SelectObject(self.hdc, vazio);
            let _ = RoundRect(
                self.hdc,
                r.left,
                r.top,
                r.right,
                r.bottom,
                raio * 2,
                raio * 2,
            );
            SelectObject(self.hdc, caneta_antiga);
            SelectObject(self.hdc, pincel_antigo);
            let _ = DeleteObject(caneta.into());
        }
    }

    /// Triangulo preenchido (a setinha ▶/▼ do Python).
    pub(crate) fn triangulo(&mut self, pontos: [(i32, i32); 3], cor: u32) {
        unsafe {
            let pincel = CreateSolidBrush(COLORREF(cor));
            let caneta = CreatePen(PS_SOLID, 1, COLORREF(cor));
            let pincel_antigo = SelectObject(self.hdc, pincel.into());
            let caneta_antiga = SelectObject(self.hdc, caneta.into());
            let pts = [
                POINT { x: pontos[0].0, y: pontos[0].1 },
                POINT { x: pontos[1].0, y: pontos[1].1 },
                POINT { x: pontos[2].0, y: pontos[2].1 },
            ];
            let _ = Polygon(self.hdc, &pts);
            SelectObject(self.hdc, pincel_antigo);
            SelectObject(self.hdc, caneta_antiga);
            let _ = DeleteObject(pincel.into());
            let _ = DeleteObject(caneta.into());
        }
    }

    pub(crate) fn linha(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, cor: u32) {
        unsafe {
            let caneta = CreatePen(PS_SOLID, 1, COLORREF(cor));
            let antiga = SelectObject(self.hdc, caneta.into());
            let _ = MoveToEx(self.hdc, x1, y1, None);
            let _ = LineTo(self.hdc, x2, y2);
            SelectObject(self.hdc, antiga);
            let _ = DeleteObject(caneta.into());
        }
    }

    /// Caixa de recorte (interseção com o recorte atual).
    pub(crate) fn recortar(&mut self, r: RECT) {
        unsafe {
            IntersectClipRect(self.hdc, r.left, r.top, r.right, r.bottom);
        }
    }

    /// Mede um texto de uma linha: largura e altura em px.
    pub(crate) fn medir(&mut self, fonte: Fonte, texto: &str) -> SIZE {
        if texto.is_empty() {
            return SIZE { cx: 0, cy: self.altura_linha(fonte) };
        }
        self.fonte(fonte);
        let mut unidades = largo_sem_zero(texto);
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe {
            DrawTextW(
                self.hdc,
                &mut unidades,
                &mut r,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
        SIZE {
            cx: r.right - r.left,
            cy: r.bottom - r.top,
        }
    }

    /// Altura de N linhas com a fonte (sem desenhar).
    pub(crate) fn altura_linha(&mut self, fonte: Fonte) -> i32 {
        self.medir(fonte, "Ag").cy
    }

    /// Desenha texto de uma linha, alinhado à esquerda; devolve a largura.
    pub(crate) fn texto(&mut self, fonte: Fonte, texto: &str, x: i32, y: i32, cor: u32) -> i32 {
        if texto.is_empty() {
            return 0;
        }
        let largura = self.medir(fonte, texto).cx;
        self.fonte(fonte);
        self.cor_texto(cor);
        let mut unidades = largo_sem_zero(texto);
        // Retangulo do tamanho real do texto, dentro da tela: nada de
        // 100.000x100.000 para o DrawTextW varrer.
        let mut r = RECT {
            left: x,
            top: y,
            right: x + largura + 2,
            bottom: y + self.altura_linha(fonte) + 2,
        };
        if r.right <= r.left || r.bottom <= r.top {
            return largura;
        }
        unsafe {
            DrawTextW(
                self.hdc,
                &mut unidades,
                &mut r,
                DT_SINGLELINE | DT_NOPREFIX | DT_LEFT,
            );
        }
        largura
    }

    /// Texto de uma linha preso ao retangulo: o que nao cabe
    /// recorta com reticencias dentro dele, nunca vaza para o
    /// vizinho. `centro` centra na horizontal; vertical sempre.
    pub(crate) fn texto_limitado(
        &mut self,
        fonte: Fonte,
        texto: &str,
        r: RECT,
        cor: u32,
        centro: bool,
    ) {
        if texto.is_empty() || largura_ret(r) <= 0 || altura_ret(r) <= 0 {
            return;
        }
        self.fonte(fonte);
        self.cor_texto(cor);
        let mut unidades = largo_sem_zero(texto);
        let mut saida = r;
        let alinhamento = if centro { DT_CENTER } else { DT_LEFT };
        unsafe {
            DrawTextW(
                self.hdc,
                &mut unidades,
                &mut saida,
                DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER | DT_END_ELLIPSIS | alinhamento,
            );
        }
    }

    /// Desenha texto com quebra de linha por palavra dentro da largura.
    pub(crate) fn texto_quebra(&mut self, fonte: Fonte, texto: &str, r: RECT, cor: u32) -> i32 {
        if texto.is_empty() || largura_ret(r) <= 0 || altura_ret(r) <= 0 {
            return 0;
        }
        self.fonte(fonte);
        self.cor_texto(cor);
        let mut unidades = largo_sem_zero(texto);
        let mut saida = r;
        unsafe {
            DrawTextW(
                self.hdc,
                &mut unidades,
                &mut saida,
                DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_TOP,
            );
        }
        saida.bottom - saida.top
    }

    /// Altura do texto quebrado numa largura (medida real, DT_CALCRECT).
    pub(crate) fn altura_quebra(&mut self, fonte: Fonte, texto: &str, largura: i32) -> i32 {
        if texto.is_empty() {
            return self.altura_linha(fonte);
        }
        self.fonte(fonte);
        let mut unidades = largo_sem_zero(texto);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: largura.max(1),
            bottom: 0,
        };
        unsafe {
            DrawTextW(
                self.hdc,
                &mut unidades,
                &mut r,
                DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_TOP,
            );
        }
        r.bottom - r.top
    }

    /// (largura, altura) de um texto quebrado numa largura.
    pub(crate) fn medir_quebra(&mut self, fonte: Fonte, texto: &str, largura: i32) -> SIZE {
        if texto.is_empty() {
            return SIZE { cx: 0, cy: self.altura_linha(fonte) };
        }
        self.fonte(fonte);
        let mut unidades = largo_sem_zero(texto);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: largura.max(1),
            bottom: 0,
        };
        unsafe {
            DrawTextW(
                self.hdc,
                &mut unidades,
                &mut r,
                DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_TOP,
            );
        }
        SIZE {
            cx: r.right - r.left,
            cy: r.bottom - r.top,
        }
    }

    /// Retângulo de foco de teclado: contorno azul claro 1 px com 1 px
    /// de respiro por fora do alvo.
    pub(crate) fn foco_teclado(&mut self, r: RECT, raio: i32) {
        self.contorno(
            RECT {
                left: r.left - 2,
                top: r.top - 2,
                right: r.right + 2,
                bottom: r.bottom + 2,
            },
            COR_AZUL_CLARO,
            raio + 2,
        );
    }
}

/// Cria o DIB top-down 32 bits e devolve o bitmap e o ponteiro dos pixels.
fn criar_dib(hdc: HDC, largura: i32, altura: i32) -> (HBITMAP, *mut u32) {
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = largura;
    info.bmiHeader.biHeight = -altura;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = 0;
    unsafe {
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(hdc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .unwrap_or_default();
        (bmp, bits as *mut u32)
    }
}
