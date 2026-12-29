//! Janelas visiveis e fechamento educado. Equivale a `visible_windows` e
//! ao `WM_CLOSE` que o Python manda antes de encerrar quem sobrou.

use crate::JanelaVisivel;

/// Janelas visiveis com titulo, com o pid dono de cada uma. E o
/// `visible_windows` do Python (la, um mapa pid -> janelas; aqui, a lista
/// plana, que quem chama agrupa como precisar).
pub fn janelas_visiveis() -> Vec<JanelaVisivel> {
    #[cfg(windows)]
    {
        imp::janelas_visiveis()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Fecha com educacao: manda `WM_CLOSE` para cada janela visivel do
/// processo e espera a resposta com `SendMessageTimeoutW` (1 segundo por
/// janela, desistindo de janela travada), dando chance de o aplicativo
/// pedir para salvar o trabalho. Quem nao tem janela, ou ignora o pedido,
/// continua rodando: encerrar depois e decisao de quem chama, como no
/// Python.
///
/// `true` so se havia pelo menos uma janela e todas responderam.
pub fn fechar_educado(pid: u32) -> bool {
    #[cfg(windows)]
    {
        imp::fechar_educado(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
        SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_CLOSE,
    };

    use crate::JanelaVisivel;

    /// Callback do EnumWindows: `lparam` carrega o ponteiro para a lista
    /// que `janelas_visiveis` esta montando.
    unsafe extern "system" fn coletar_janela(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` e o ponteiro para o Vec<JanelaVisivel> vivo em
        // `janelas_visiveis`, que so chama EnumWindows com ele e espera a
        // enumeracao terminar antes de usar a lista de novo. O callback
        // roda na mesma thread, sem acesso concorrente.
        let janelas = unsafe { &mut *(lparam.0 as *mut Vec<JanelaVisivel>) };
        // SAFETY: `hwnd` e a janela que o Windows esta enumerando; as tres
        // consultas so leem estado dela.
        let visivel_com_titulo = unsafe {
            IsWindowVisible(hwnd).as_bool() && GetWindowTextLengthW(hwnd) > 0
        };
        if visivel_com_titulo {
            let mut pid: u32 = 0;
            // SAFETY: `pid` e um u32 vivo; a API escreve o dono da janela
            // nele.
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            if pid != 0 {
                janelas.push(JanelaVisivel {
                    pid,
                    hwnd: hwnd.0 as usize,
                });
            }
        }
        // Continuar enumerando, igual ao `return True` do Python.
        BOOL(1)
    }

    pub(super) fn janelas_visiveis() -> Vec<JanelaVisivel> {
        let mut janelas: Vec<JanelaVisivel> = Vec::new();
        // SAFETY: o callback recebe o ponteiro para `janelas`, que vive
        // ate EnumWindows voltar; ver o SAFETY do callback. Erro na
        // enumeracao devolve o que ja foi coletado.
        let _ = unsafe {
            EnumWindows(
                Some(coletar_janela),
                LPARAM(&mut janelas as *mut Vec<JanelaVisivel> as isize),
            )
        };
        janelas
    }

    pub(super) fn fechar_educado(pid: u32) -> bool {
        let janelas: Vec<JanelaVisivel> = janelas_visiveis()
            .into_iter()
            .filter(|janela| janela.pid == pid)
            .collect();
        if janelas.is_empty() {
            return false;
        }
        let mut todas_responderam = true;
        for janela in janelas {
            let hwnd = HWND(janela.hwnd as *mut std::ffi::c_void);
            // SAFETY: `hwnd` veio da enumeracao que acabou de acontecer;
            // se a janela ja fechou, SendMessageTimeoutW apenas falha e o
            // retorno zero marca a recusa, sem efeito colateral. O timeout
            // com SMTO_ABORTIFHUNG impede janela travada de segurar o
            // ciclo.
            let respondeu = unsafe {
                SendMessageTimeoutW(
                    hwnd,
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    1000,
                    None,
                )
            };
            if respondeu.0 == 0 {
                todas_responderam = false;
            }
        }
        todas_responderam
    }
}
