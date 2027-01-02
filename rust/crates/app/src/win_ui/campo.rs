//! Caixas de texto nativas (EDIT) com validação na digitação, igual à
//! regra do Python (`aplicar_validacao_entrada`): caractere que não faz
//! sentido no campo não entra, nem colando; vazio durante a edição vale;
//! o valor final é corrigido ao sair do campo ou apertar Enter.

use super::*;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use modo_foco_core::version::UPDATE_CUSTOM_MAX_MINUTES;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};

pub(crate) const ID_EDIT_BASE: usize = 900;

impl CampoId {
    pub(crate) fn id(self) -> Id {
        match self {
            CampoId::VinculoNome => Id::VinculoNome,
            CampoId::PesquisaProcessos => Id::PesquisaProcessos,
            CampoId::PesquisaPrioridade => Id::PesquisaPrioridade,
            CampoId::CpuPersonalizado => Id::CpuPersonalizado,
            CampoId::CpuEspera => Id::CpuEspera,
            CampoId::ValvulaLimite => Id::ValvulaLimite,
            CampoId::IntervaloCustom => Id::IntervaloCustom,
            CampoId::RamCustom => Id::RamCustom,
        }
    }

}

impl Janela {
    /// Cria (uma vez) as caixas de texto, escondidas, com a subclass que
    /// valida a digitação.
    pub(crate) fn criar_campos(&mut self) {
        let instancia = unsafe { GetModuleHandleW(None).unwrap_or_default() };
        for (i, id) in [
            CampoId::VinculoNome,
            CampoId::PesquisaProcessos,
            CampoId::PesquisaPrioridade,
            CampoId::CpuPersonalizado,
            CampoId::CpuEspera,
            CampoId::ValvulaLimite,
            CampoId::IntervaloCustom,
            CampoId::RamCustom,
        ]
        .iter()
        .enumerate()
        {
            if self.edits.contains_key(id) {
                continue;
            }
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    PCWSTR(largo("EDIT").as_ptr()),
                    PCWSTR(largo("").as_ptr()),
                    WS_CHILD | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::ES_AUTOHSCROLL as u32)
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::ES_LEFT as u32),
                    0,
                    0,
                    10,
                    10,
                    Some(self.hwnd),
                    Some(HMENU((ID_EDIT_BASE + i) as *mut _)),
                    Some(instancia.into()),
                    None,
                )
            };
            // Falha nao grava HWND nulo para sempre: sem inserir,
            // a proxima chamada de criar_campos tenta de novo.
            let Ok(hwnd) = hwnd else {
                diagnostico("campo", "CreateWindowExW do EDIT falhou; tenta de novo depois");
                continue;
            };
            if hwnd.is_invalid() {
                continue;
            }
            unsafe {
                let _ = SetWindowSubclass(hwnd, Some(subclass_campo), 1, *id as usize);
                aplicar_limite_e_margem(hwnd, id.regra(), self.escala);
            }
            self.edits.insert(*id, hwnd);
            self.campos_texto.entry(*id).or_default();
        }
        self.sincronizar_campos();
    }

    pub(crate) fn aplicar_fonte_campo(&mut self, id: CampoId, fonte: HFONT) {
        if let Some(hwnd) = self.edits.get(&id) {
            unsafe {
                SendMessageW(*hwnd, 0x0030 /* WM_SETFONT */, Some(WPARAM(fonte.0 as usize)), Some(LPARAM(1)));
                aplicar_limite_e_margem(*hwnd, id.regra(), self.escala);
            }
        }
    }

    /// Esc dentro do campo: pesquisa limpa (e a lista volta),
    /// numero volta ao valor salvo, nome fica como esta. Nos
    /// tres, o foco sai do campo sem perder texto indevidamente.
    pub(crate) fn esc_no_campo(&mut self, id: CampoId) {
        match id {
            CampoId::PesquisaProcessos | CampoId::PesquisaPrioridade => {
                self.definir_texto_campo(id, "");
            }
            CampoId::VinculoNome => {}
            _ => {
                // Reverte para o valor vigente salvo.
                self.sincronizar_campos_forcado(id);
            }
        }
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        self.ui.foco = Some(id.id());
        self.despertar();
    }

    fn sincronizar_campos_forcado(&mut self, id: CampoId) {
        // sincronizar_campos pula o campo em foco; aqui o Esc
        // quer justamente reverter ele: tira o foco antes.
        unsafe {
            let _ = SetFocus(Some(self.hwnd));
        }
        let _ = id;
        self.sincronizar_campos();
    }

    /// Traz para as caixas os valores atuais da configuração (abertura e
    /// mudanças feitas por fora, como a válvula desligando o limitador).
    pub(crate) fn sincronizar_campos(&mut self) {
        let (_, _, personalizado) = self.ponte.teto_limitador();
        let mut valores: Vec<(CampoId, String)> = vec![
            (CampoId::CpuPersonalizado, formatar_percent(personalizado)),
            (CampoId::CpuEspera, self.ponte.espera_limitador().to_string()),
            (CampoId::ValvulaLimite, formatar_percent(self.ponte.valvula_limite_cpu())),
            (
                CampoId::IntervaloCustom,
                update_interval_minutes(&self.ponte.config).to_string(),
            ),
        ];
        // Memória de quem voltar: mostra o valor salvo só quando é
        // personalizado (fora das opções prontas), igual ao Python.
        let mb_salvo = self.ponte.config.get("limitador_ram_mb").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let personalizado = ![0.0, 250.0, 500.0, 1024.0, 2048.0].iter().any(|o| (*o - mb_salvo).abs() < f64::EPSILON);
        valores.push((CampoId::RamCustom, if personalizado && mb_salvo > 0.0 { format!("{}", mb_salvo as u64) } else { String::new() }));
        for (id, texto) in valores {
            if self.foco_em_campo_id(id) {
                continue; // a pessoa está digitando: não mexe
            }
            // Caixa sempre mostrando o valor vigente: quem abre a
            // tela tem que ver o que está selecionado, sem caixa
            // vazia fingindo que nada foi escolhido.
            if self.texto_campo(id) != texto {
                self.definir_texto_campo(id, &texto);
            }
        }
        if self.ui.intervalo_personalizado == false && !UPDATE_INTERVALS.contains(&update_interval_minutes(&self.ponte.config)) {
            self.ui.intervalo_personalizado = true;
        }
    }

    pub(crate) fn foco_em_campo_id(&self, id: CampoId) -> bool {
        unsafe {
            let foco = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus();
            self.edits.get(&id).map(|h| *h == foco).unwrap_or(false)
        }
    }

    pub(crate) fn texto_campo(&self, id: CampoId) -> String {
        self.campos_texto.get(&id).cloned().unwrap_or_default()
    }

    pub(crate) fn definir_texto_campo(&mut self, id: CampoId, texto: &str) {
        let Some(hwnd) = self.edits.get(&id) else {
            return;
        };
        let unidades = largo(texto);
        unsafe {
            let _ = SetWindowTextW(*hwnd, PCWSTR(unidades.as_ptr()));
            // Cursor no comeco: cursor no fim rolava o texto para a
            // esquerda e o numero nascia cortado na caixa estreita,
            // obrigando a voltar com a setinha (2026-12-30).
            let _ = SendMessageW(*hwnd, EM_SETSEL as u32, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        self.campos_texto.insert(id, texto.to_string());
    }

    /// Notificações dos controles (WM_COMMAND do pai).
    pub(crate) fn comando_campo(&mut self, id_ctrl: usize, notificacao: usize, hwnd_campo: isize) {
        let Some((id, _)) = self.edits.iter().find(|(_, h)| h.0 as isize == hwnd_campo) else {
            let _ = id_ctrl;
            return;
        };
        let id = *id;
        match notificacao {
            EN_CHANGE => {
                let texto = ler_texto(*self.edits.get(&id).unwrap());
                self.campos_texto.insert(id, texto);
                if id == CampoId::CpuPersonalizado || id == CampoId::VinculoNome || id == CampoId::PesquisaProcessos || id == CampoId::PesquisaPrioridade {
                    // Vinculo: as sugestoes de complemento acompanham
                    // cada letra digitada.
                    self.despertar();
                }
            }
            EN_SETFOCUS => {
                self.ui.foco = Some(id.id());
                self.despertar();
            }
            EN_KILLFOCUS => self.ao_sair_campo(id),
            _ => {}
        }
    }

    /// Enter dentro da caixa: corrige e salva, como o FocusOut.
    pub(crate) fn enter_no_campo(&mut self) -> bool {
        unsafe {
            let foco = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus();
            if let Some((id, _)) = self.edits.iter().find(|(_, h)| **h == foco) {
                let id = *id;
                self.ao_sair_campo(id);
                return true;
            }
        }
        false
    }

    /// Valor final corrigido ao sair/Enter, igual a cada campo do Python.
    pub(crate) fn ao_sair_campo(&mut self, id: CampoId) {
        let texto = self.texto_campo(id);
        match id {
            CampoId::VinculoNome | CampoId::PesquisaProcessos | CampoId::PesquisaPrioridade => {}
            CampoId::CpuPersonalizado => {
                let (ligado, opcao, ultimo, espera) = {
                    let (opcao, _, ultimo) = self.ponte.teto_limitador();
                    (self.ponte.limitador_ligado(), opcao, ultimo, self.ponte.espera_limitador())
                };
                let valor = parse_percent(&texto, ultimo);
                self.definir_texto_campo(id, &formatar_percent(valor));
                self.ponte.definir_limitador(ligado, &opcao, valor, espera);
            }
            CampoId::CpuEspera => {
                let (ligado, opcao, personalizado) = {
                    let (opcao, _, personalizado) = self.ponte.teto_limitador();
                    (self.ponte.limitador_ligado(), opcao, personalizado)
                };
                let gatilho = if texto.trim().is_empty() {
                    3
                } else {
                    texto.trim().parse::<i64>().unwrap_or(3)
                };
                let gatilho = gatilho.clamp(0, 30);
                self.definir_texto_campo(id, &gatilho.to_string());
                self.ponte.definir_limitador(ligado, &opcao, personalizado, gatilho);
            }
            CampoId::ValvulaLimite => {
                let atual = self.ponte.valvula_limite_cpu();
                let valor = texto
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .map(|v| v.clamp(1.0, 50.0))
                    .unwrap_or(atual);
                self.definir_texto_campo(id, &formatar_percent(valor));
                self.ponte.definir_valvula(self.ponte.valvula_ligada(), valor);
            }
            CampoId::IntervaloCustom => {
                let minutos = if texto.trim().is_empty() {
                    30
                } else {
                    texto.trim().parse::<u64>().unwrap_or(30)
                };
                let minutos = minutos.clamp(1, UPDATE_CUSTOM_MAX_MINUTES);
                self.definir_texto_campo(id, &minutos.to_string());
                self.ponte.definir_intervalo_atualizacao(minutos);
            }
            CampoId::RamCustom => {
                // Só vale com "Personalizado" escolhido; vazio volta ao
                // último salvo, sem erro.
                let salvou = self
                    .ponte
                    .config
                    .get("limitador_ram_mb")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0) as u64;
                if texto.trim().is_empty() {
                    self.definir_texto_campo(id, &if salvou > 0 { salvou.to_string() } else { String::new() });
                    return;
                }
                let valor = texto.trim().parse::<u64>().unwrap_or(salvou).clamp(1, 65536);
                self.definir_texto_campo(id, &valor.to_string());
                self.ponte.definir_ram_voltar(valor as f64);
            }
        }
        self.layout_sujo = true;
        self.despertar();
    }
}

/// Teto de caracteres de cada regra (EM_LIMITTEXT): campo nao
/// aloca sem limite nem aceita colagem gigante.
pub(crate) fn limite_texto(regra: TipoCaixa) -> usize {
    match regra {
        TipoCaixa::NomeLivre => 200,
        TipoCaixa::NomeAplicativo => 260,
        TipoCaixa::Percentual { .. } => 16,
        TipoCaixa::Segundos { .. } => 10,
        TipoCaixa::Megabytes { .. } => 10,
    }
}

pub(crate) unsafe fn aplicar_limite_e_margem(hwnd: HWND, regra: TipoCaixa, escala: f32) {
    // EM_LIMITTEXT em caracteres; margem na escala do DPI.
    let _ = SendMessageW(
        hwnd,
        0x00C5, // EM_LIMITTEXT
        Some(WPARAM(limite_texto(regra))),
        Some(LPARAM(0)),
    );
    let margem_px = px(escala, 10).max(0) as usize;
    let margem = margem_px | (margem_px << 16);
    let _ = SendMessageW(
        hwnd,
        0x00D3, // EM_SETMARGINS
        Some(WPARAM(3)), // EC_LEFTMARGIN|EC_RIGHTMARGIN
        Some(LPARAM(margem as isize)),
    );
}

thread_local! {
    /// Regra de cada EDIT de dialogo (o subclass le daqui; antes
    /// era sempre NomeLivre, ignorando a regra do campo).
    static REGRAS_DIALOGO: std::cell::RefCell<std::collections::HashMap<isize, TipoCaixa>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// Par substituto alto esperando o baixo (emoji no WM_CHAR
    /// chega em duas unidades UTF-16).
    static PAR_PENDENTE: std::cell::RefCell<std::collections::HashMap<isize, u16>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub(crate) fn registrar_regra_dialogo(hwnd: HWND, regra: TipoCaixa) {
    REGRAS_DIALOGO.with(|m| {
        m.borrow_mut().insert(hwnd.0 as isize, regra);
    });
}

fn regra_dialogo(hwnd: HWND) -> TipoCaixa {
    REGRAS_DIALOGO.with(|m| {
        m.borrow()
            .get(&(hwnd.0 as isize))
            .copied()
            .unwrap_or(TipoCaixa::NomeLivre)
    })
}

/// WM_CHAR com par substituto: devolve Some(resultado) se tratou
/// (engoliu ou inseriu o caractere inteiro), None para passar ao
/// EDIT pelo caminho normal. Emoji nao vira '\0' nem some.
unsafe fn tratar_char(hwnd: HWND, regra: TipoCaixa, ch: u16) -> Option<LRESULT> {
    let chave = hwnd.0 as isize;
    if (0xD800..0xDC00).contains(&ch) {
        // Alto: guarda e espera o baixo.
        PAR_PENDENTE.with(|m| {
            m.borrow_mut().insert(chave, ch);
        });
        return Some(LRESULT(0));
    }
    if (0xDC00..0xE000).contains(&ch) {
        let alto = PAR_PENDENTE.with(|m| m.borrow_mut().remove(&chave));
        let Some(alto) = alto else {
            return Some(LRESULT(0));
        };
        let unidades = [alto, ch];
        let texto = String::from_utf16_lossy(&unidades).to_string();
        let proposta = texto_proposto(hwnd, &texto);
        if aceita_digitando(regra, &proposta)
            && dentro_do_maximo(regra, &proposta)
            && modo_foco_win::puro_ui::unidades_utf16(&proposta) <= limite_texto(regra)
        {
            let largo_texto = largo(&texto);
            let _ = SendMessageW(
                hwnd,
                EM_REPLACESEL as u32,
                Some(WPARAM(1)),
                Some(LPARAM(largo_texto.as_ptr() as isize)),
            );
        }
        return Some(LRESULT(0));
    }
    PAR_PENDENTE.with(|m| {
        m.borrow_mut().remove(&chave);
    });
    if ch == 0x0D || ch == 0x09 {
        return Some(LRESULT(0));
    }
    if ch < 0x20 || ch == 0x7F {
        return None;
    }
    let Some(c) = char::from_u32(ch as u32) else {
        return Some(LRESULT(0));
    };
    let proposta = texto_proposto(hwnd, &c.to_string());
    if aceita_digitando(regra, &proposta)
        && dentro_do_maximo(regra, &proposta)
        && modo_foco_win::puro_ui::unidades_utf16(&proposta) <= limite_texto(regra)
    {
        None
    } else {
        Some(LRESULT(0))
    }
}

/// Subclass da caixa: filtra caractere e colagem pelo que o campo aceita.
unsafe extern "system" fn subclass_campo(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    referencia: usize,
) -> LRESULT {
    let Some(id) = todos_campos().into_iter().find(|c| *c as usize == referencia) else {
        return DefSubclassProc(hwnd, msg, wparam, lparam);
    };
    let regra = id.regra();
    match msg {
        WM_CHAR => match tratar_char(hwnd, regra, wparam.0 as u16) {
            Some(resultado) => resultado,
            None => DefSubclassProc(hwnd, msg, wparam, lparam),
        },
        WM_PASTE => {
            let Some(colado) = texto_da_area_de_transferencia(hwnd) else {
                return LRESULT(0);
            };
            let proposta = texto_proposto(hwnd, &colado);
            if aceita_digitando(regra, &proposta)
                && dentro_do_maximo(regra, &proposta)
                && modo_foco_win::puro_ui::unidades_utf16(&proposta) <= limite_texto(regra)
            {
                let unidades = largo(&colado);
                let _ = SendMessageW(hwnd, EM_REPLACESEL as u32, Some(WPARAM(1)), Some(LPARAM(unidades.as_ptr() as isize)));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let repetida = modo_foco_win::puro_ui::tecla_repetida(lparam.0);
            if wparam.0 == VK_RETURN {
                if !repetida {
                    if let Some(j) = janela() {
                        j.enter_no_campo();
                    }
                }
                return LRESULT(0);
            }
            if wparam.0 == VK_TAB {
                if let Some(j) = janela() {
                    j.tecla(VK_TAB, repetida);
                }
                return LRESULT(0);
            }
            if wparam.0 == VK_ESCAPE {
                if !repetida {
                    if let Some(j) = janela() {
                        j.esc_no_campo(id);
                    }
                }
                return LRESULT(0);
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_campo), 1);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}

fn todos_campos() -> [CampoId; 8] {
    [
        CampoId::VinculoNome,
        CampoId::PesquisaProcessos,
        CampoId::PesquisaPrioridade,
        CampoId::CpuPersonalizado,
        CampoId::CpuEspera,
        CampoId::ValvulaLimite,
        CampoId::IntervaloCustom,
        CampoId::RamCustom,
    ]
}

/// Texto da caixa com a seleção atual trocada pelo que foi digitado.
/// A seleção do EDIT conta unidades UTF-16; a conversão anda pelos
/// caracteres sem alocar Vec<char> a cada tecla.
unsafe fn texto_proposto(hwnd: HWND, entrada: &str) -> String {
    let atual = ler_texto(hwnd);
    let mut inicio = 0i32;
    let mut fim = 0i32;
    let _ = SendMessageW(
        hwnd,
        0x00B0, // EM_GETSEL
        Some(WPARAM(&mut inicio as *mut i32 as usize)),
        Some(LPARAM(&mut fim as *mut i32 as isize)),
    );
    let (ini_u, fim_u) = (inicio.max(0) as usize, fim.max(0) as usize);
    // Unidade UTF-16 -> byte, andando uma vez pelo texto.
    let byte_de = |alvo: usize| -> usize {
        let mut unidades = 0usize;
        for (byte, c) in atual.char_indices() {
            if unidades >= alvo {
                return byte;
            }
            unidades += c.len_utf16();
        }
        atual.len()
    };
    let ini = byte_de(ini_u);
    let fi = byte_de(fim_u).max(ini);
    let mut proposta = String::with_capacity(atual.len() + entrada.len());
    proposta.push_str(&atual[..ini]);
    proposta.push_str(entrada);
    proposta.push_str(&atual[fi..]);
    proposta
}

pub(crate) fn ler_texto(hwnd: HWND) -> String {
    // Tamanho exato: buffer fixo cortava nome longo em silêncio.
    let comprimento = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(hwnd).max(0) as usize
    };
    let mut buffer = vec![0u16; comprimento + 1];
    unsafe {
        let n = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buffer);
        buffer.truncate(n.max(0) as usize);
    }
    String::from_utf16_lossy(&buffer)
}

fn dentro_do_maximo(regra: TipoCaixa, texto: &str) -> bool {
    match regra {
        TipoCaixa::Segundos { .. } | TipoCaixa::Megabytes { .. } if texto.is_empty() => true,
        TipoCaixa::Segundos { max, .. } => texto.trim().parse::<u64>().map(|v| v <= max as u64).unwrap_or(true),
        // RAM_LIMIT_MAX_MB do Python.
        TipoCaixa::Megabytes { .. } => texto.trim().parse::<u64>().map(|v| v <= 65_536).unwrap_or(true),
        _ => true,
    }
}

/// Conteúdo da Área de Transferência como texto (ou None).
/// Colar não-texto (imagem, arquivo) não trava a área de
/// transferência: ela fecha em toda saída, inclusive quando não
/// há texto. A leitura tem teto e nunca passa do tamanho real
/// do bloco; texto acima do teto não cola truncado.
unsafe fn texto_da_area_de_transferencia(hwnd: HWND) -> Option<String> {
    OpenClipboard(Some(hwnd)).ok()?;
    // Daqui em diante a área está aberta: toda saída fecha.
    let resultado = (|| {
        let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
        let global = windows::Win32::Foundation::HGLOBAL(handle.0);
        let tamanho_bytes = GlobalSize(global);
        if tamanho_bytes == 0 {
            return None;
        }
        let ptr = GlobalLock(global) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let cabem = tamanho_bytes / 2;
        let limite = cabem.min(crate::exibicao::COLAGEM_MAX_CARACTERES + 1);
        let fatia = std::slice::from_raw_parts(ptr, limite);
        let fim = fatia.iter().position(|c| *c == 0);
        let texto = crate::exibicao::caracteres_colagem(tamanho_bytes, fim)
            .map(|n| String::from_utf16_lossy(&fatia[..n.min(limite)]).to_string());
        let _ = GlobalUnlock(global);
        texto
    })();
    let _ = CloseClipboard();
    resultado
}

/// Subclass da caixa de texto dos diálogos: valida pela regra do
/// campo (registrada na criação), Enter/Tab/Esc são do diálogo
/// (repassados ao pai), repetição não confirma de novo.
pub(crate) unsafe extern "system" fn subclass_campo_dialogo(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref: usize,
) -> LRESULT {
    let regra = regra_dialogo(hwnd);
    match msg {
        WM_CHAR => match tratar_char(hwnd, regra, wparam.0 as u16) {
            Some(resultado) => resultado,
            None => DefSubclassProc(hwnd, msg, wparam, lparam),
        },
        WM_KEYDOWN => {
            if wparam.0 == VK_RETURN || wparam.0 == VK_TAB || wparam.0 == VK_ESCAPE {
                let repetida = modo_foco_win::puro_ui::tecla_repetida(lparam.0);
                if repetida && wparam.0 != VK_TAB {
                    return LRESULT(0);
                }
                // Repassa à janela do diálogo (pai), que decide:
                // Esc cancela o diálogo mesmo com o foco no nome.
                let pai = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
                if !pai.is_invalid() {
                    SendMessageW(pai, WM_KEYDOWN, Some(wparam), Some(lparam));
                }
                return LRESULT(0);
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        WM_PASTE => {
            let Some(colado) = texto_da_area_de_transferencia(hwnd) else {
                return LRESULT(0);
            };
            let proposta = texto_proposto(hwnd, &colado);
            if aceita_digitando(regra, &proposta)
                && dentro_do_maximo(regra, &proposta)
                && modo_foco_win::puro_ui::unidades_utf16(&proposta) <= limite_texto(regra)
            {
                let unidades = largo(&colado);
                let _ = SendMessageW(hwnd, EM_REPLACESEL as u32, Some(WPARAM(1)), Some(LPARAM(unidades.as_ptr() as isize)));
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            REGRAS_DIALOGO.with(|m| {
                m.borrow_mut().remove(&(hwnd.0 as isize));
            });
            PAR_PENDENTE.with(|m| {
                m.borrow_mut().remove(&(hwnd.0 as isize));
            });
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_campo_dialogo), 2);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}
