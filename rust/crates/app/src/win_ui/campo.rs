//! Caixas de texto nativas (EDIT) com validação na digitação, igual à
//! regra do Python (`aplicar_validacao_entrada`): caractere que não faz
//! sentido no campo não entra, nem colando; vazio durante a edição vale;
//! o valor final é corrigido ao sair do campo ou apertar Enter.

use super::*;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use modo_foco_core::version::UPDATE_CUSTOM_MAX_MINUTES;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};

pub(crate) const ID_EDIT_BASE: usize = 900;

impl CampoId {
    pub(crate) fn id(self) -> Id {
        match self {
            CampoId::VinculoNome => Id::VinculoNome,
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
            }
            .unwrap_or_default();
            unsafe {
                let _ = SetWindowSubclass(hwnd, Some(subclass_campo), 1, *id as usize);
                // Respiro do texto: longe da lateral e um tiquinho
                // abaixo do topo, quase no centro (EM_SETMARGINS).
                let margem = 8usize | (8usize << 16);
                SendMessageW(hwnd, 0x00D3 /* EM_SETMARGINS */, Some(WPARAM(3 /* EC_LEFTMARGIN|EC_RIGHTMARGIN */)), Some(LPARAM(margem as isize)));
            }
            self.edits.insert(*id, hwnd);
            self.campos_texto.insert(*id, String::new());
        }
        self.sincronizar_campos();
    }

    pub(crate) fn aplicar_fonte_campo(&mut self, id: CampoId, fonte: HFONT) {
        if let Some(hwnd) = self.edits.get(&id) {
            unsafe {
                SendMessageW(*hwnd, 0x0030 /* WM_SETFONT */, Some(WPARAM(fonte.0 as usize)), Some(LPARAM(1)));
            }
        }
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
        let mb_salvo = self.ponte.config.get("limitador_ram_mb").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let personalizado = ![0.0, 250.0, 500.0, 1024.0, 2048.0].iter().any(|o| (*o - mb_salvo).abs() < f64::EPSILON);
        valores.push((CampoId::RamCustom, if personalizado && mb_salvo > 0.0 { format!("{}", mb_salvo as u64) } else { String::new() }));
        for (id, texto) in valores {
            if self.foco_em_campo_id(id) {
                continue; // a pessoa está digitando: não mexe
            }
            self.definir_texto_campo(id, &texto);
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
            // Cursor no fim.
            let _ = SendMessageW(*hwnd, EM_SETSEL as u32, Some(WPARAM(texto.len())), Some(LPARAM(texto.len() as isize)));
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
                let mut buffer = vec![0u16; 512];
                unsafe {
                    let n = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(
                        *self.edits.get(&id).unwrap(),
                        &mut buffer,
                    );
                    buffer.truncate(n.max(0) as usize);
                }
                let texto = String::from_utf16_lossy(&buffer).to_string();
                self.campos_texto.insert(id, texto);
                if id == CampoId::CpuPersonalizado || id == CampoId::VinculoNome {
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
            CampoId::VinculoNome => {}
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
                    .unwrap_or(0.0) as u64;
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
        WM_CHAR => {
            let ch = wparam.0 as u16;
            // Controle (Backspace, Delete, setas, Home/End, Esc) passa;
            // Enter e Tab são tratados no WM_KEYDOWN.
            if ch == 0x0D || ch == 0x09 {
                return LRESULT(0);
            }
            if ch < 0x20 || ch == 0x7F {
                return DefSubclassProc(hwnd, msg, wparam, lparam);
            }
            let c = char::from_u32(ch as u32).unwrap_or('\0');
            let proposta = texto_proposto(hwnd, &c.to_string());
            if aceita_digitando(regra, &proposta) && dentro_do_maximo(regra, &proposta) {
                DefSubclassProc(hwnd, msg, wparam, lparam)
            } else {
                LRESULT(0)
            }
        }
        WM_PASTE => {
            let Some(colado) = texto_da_area_de_transferencia(hwnd) else {
                return LRESULT(0);
            };
            let proposta = texto_proposto(hwnd, &colado);
            if aceita_digitando(regra, &proposta) && dentro_do_maximo(regra, &proposta) {
                let unidades = largo(&colado);
                let _ = SendMessageW(hwnd, EM_REPLACESEL as u32, Some(WPARAM(1)), Some(LPARAM(unidades.as_ptr() as isize)));
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 == VK_RETURN {
                if let Some(j) = janela() {
                    j.enter_no_campo();
                }
                return LRESULT(0);
            }
            if wparam.0 == VK_TAB {
                if let Some(j) = janela() {
                    j.tecla(VK_TAB);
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

fn todos_campos() -> [CampoId; 6] {
    [
        CampoId::VinculoNome,
        CampoId::CpuPersonalizado,
        CampoId::CpuEspera,
        CampoId::ValvulaLimite,
        CampoId::IntervaloCustom,
        CampoId::RamCustom,
    ]
}

/// Texto da caixa com a seleção atual trocada pelo que foi digitado.
unsafe fn texto_proposto(hwnd: HWND, entrada: &str) -> String {
    let atual = ler_texto(hwnd);
    let mut inicio = 0i32;
    let mut fim = 0i32;
    let _ = SendMessageW(
        hwnd,
        0x00B0 /* EM_GETSEL */,
        Some(WPARAM(&mut inicio as *mut i32 as usize)),
        Some(LPARAM(&mut fim as *mut i32 as isize)),
    );
    let (ini, fi) = (inicio.max(0) as usize, fim.max(0) as usize);
    let chars: Vec<char> = atual.chars().collect();
    let ini = ini.min(chars.len());
    let fi = fi.max(ini).min(chars.len());
    let mut proposta: String = chars[..ini].iter().collect();
    proposta.push_str(entrada);
    proposta.extend(chars[fi..].iter());
    proposta
}

pub(crate) fn ler_texto(hwnd: HWND) -> String {
    let mut buffer = vec![0u16; 1024];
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
unsafe fn texto_da_area_de_transferencia(hwnd: HWND) -> Option<String> {
    let _ = OpenClipboard(Some(hwnd)).ok()?;
    let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
    let global = windows::Win32::Foundation::HGLOBAL(handle.0);
    let ptr = GlobalLock(global) as *const u16;
    if ptr.is_null() {
        let _ = GlobalUnlock(global);
        let _ = CloseClipboard();
        return None;
    }
    let mut n = 0usize;
    while *ptr.add(n) != 0 && n < 16_384 {
        n += 1;
    }
    let texto = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, n)).to_string();
    let _ = GlobalUnlock(global);
    let _ = CloseClipboard();
    Some(texto)
}

/// Subclass da caixa de texto dos diálogos (nome de perfil): nenhum
/// caractere de controle entra; Enter e Tab são do diálogo.
pub(crate) unsafe extern "system" fn subclass_campo_dialogo(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref: usize,
) -> LRESULT {
    match msg {
        WM_CHAR => {
            let ch = wparam.0 as u16;
            if ch == 0x0D || ch == 0x09 {
                return LRESULT(0);
            }
            if ch < 0x20 || ch == 0x7F {
                return DefSubclassProc(hwnd, msg, wparam, lparam);
            }
            let c = char::from_u32(ch as u32).unwrap_or('\0');
            let proposta = texto_proposto(hwnd, &c.to_string());
            if aceita_digitando(TipoCaixa::NomeLivre, &proposta) {
                DefSubclassProc(hwnd, msg, wparam, lparam)
            } else {
                LRESULT(0)
            }
        }
        WM_KEYDOWN => {
            if wparam.0 == VK_RETURN || wparam.0 == VK_TAB {
                // Repassa à janela do diálogo (pai), que decide.
                let pai = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
                SendMessageW(pai, WM_KEYDOWN, Some(wparam), Some(lparam));
                return LRESULT(0);
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        WM_PASTE => {
            let Some(colado) = texto_da_area_de_transferencia(hwnd) else {
                return LRESULT(0);
            };
            let proposta = texto_proposto(hwnd, &colado);
            if aceita_digitando(TipoCaixa::NomeLivre, &proposta) {
                let unidades = largo(&colado);
                let _ = SendMessageW(hwnd, EM_REPLACESEL as u32, Some(WPARAM(1)), Some(LPARAM(unidades.as_ptr() as isize)));
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_campo_dialogo), 2);
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
        _ => DefSubclassProc(hwnd, msg, wparam, lparam),
    }
}
