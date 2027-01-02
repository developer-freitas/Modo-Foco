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

/// `fechar_educado` só se o pid ainda for o processo esperado
/// (nome/caminho/criação conferidos agora).
pub fn fechar_educado_identidade(
    pid: u32,
    lower: &str,
    caminho: &str,
    criado_em: Option<u64>,
) -> bool {
    if !crate::conferir_identidade(pid, lower, caminho, criado_em) {
        return false;
    }
    fechar_educado(pid)
}

/// Esconde (SW_HIDE, sem roubar foco) as janelas visiveis dos
/// processos com este nome de executavel, exceto os pids em
/// `preservar` (janelas que ja existiam antes do relancamento).
/// Devolve quantas esconderam de verdade. Prefira
/// [`esconder_janelas_dos_pids`] com os pids relancados: por nome,
/// copia nova aberta pela pessoa durante a vigia some junto.
pub fn esconder_janelas_do_executavel(lower: &str, preservar: &std::collections::HashSet<u32>) -> usize {
    #[cfg(windows)]
    {
        imp::esconder_janelas_do_executavel(lower, preservar)
    }
    #[cfg(not(windows))]
    {
        let _ = (lower, preservar);
        0
    }
}

/// Esconde as janelas visiveis exatamente destes pids (as
/// instancias relancadas, identificadas por pid — nao por nome:
/// copia nova aberta pela pessoa nao some junto). Devolve quantas
/// esconderam de verdade (conferido depois do SW_HIDE).
pub fn esconder_janelas_dos_pids(pids: &std::collections::HashSet<u32>) -> usize {
    #[cfg(windows)]
    {
        imp::esconder_janelas_dos_pids(pids)
    }
    #[cfg(not(windows))]
    {
        let _ = pids;
        0
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
        SendMessageTimeoutW, ShowWindow, SMTO_ABORTIFHUNG, SW_HIDE, WM_CLOSE,
    };

    use crate::JanelaVisivel;

    /// Janela coletada na enumeracao: pid dono conferido na hora,
    /// visibilidade e titulo para decidir o pedido educado.
    struct JanelaColetada {
        pid: u32,
        hwnd: HWND,
        visivel: bool,
        tem_titulo: bool,
    }

    unsafe extern "system" fn coletar_janela(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` e o ponteiro para o Vec vivo em
        // `enumerar_janelas`, que espera a enumeracao terminar.
        let janelas = unsafe { &mut *(lparam.0 as *mut Vec<JanelaColetada>) };
        let mut pid: u32 = 0;
        // SAFETY: consultas de leitura sobre a janela enumerada.
        let (visivel, tem_titulo) = unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            (
                IsWindowVisible(hwnd).as_bool(),
                GetWindowTextLengthW(hwnd) > 0,
            )
        };
        if pid != 0 {
            janelas.push(JanelaColetada {
                pid,
                hwnd,
                visivel,
                tem_titulo,
            });
        }
        BOOL(1)
    }

    fn enumerar_janelas() -> Vec<JanelaColetada> {
        let mut janelas: Vec<JanelaColetada> = Vec::new();
        // SAFETY: callback recebe o ponteiro para `janelas` vivo ate
        // EnumWindows voltar.
        let _ = unsafe {
            EnumWindows(
                Some(coletar_janela),
                LPARAM(&mut janelas as *mut Vec<JanelaColetada> as isize),
            )
        };
        janelas
    }

    /// HWND ainda e janela deste pid? Revalida antes de agir:
    /// HWND/pid reusado entre enumerar e agir nao recebe a acao.
    fn ainda_do_pid(hwnd: HWND, pid: u32) -> bool {
        let mut dono: u32 = 0;
        // SAFETY: consultas de leitura; janela morta devolve falso.
        unsafe {
            IsWindow(Some(hwnd)).as_bool()
                && GetWindowThreadProcessId(hwnd, Some(&mut dono)) != 0
                && dono == pid
        }
    }

    pub(super) fn janelas_visiveis() -> Vec<JanelaVisivel> {
        enumerar_janelas()
            .into_iter()
            .filter(|j| j.visivel && j.tem_titulo)
            .map(|j| JanelaVisivel {
                pid: j.pid,
                hwnd: j.hwnd.0 as usize,
            })
            .collect()
    }

    pub(super) fn esconder_janelas_dos_pids(pids: &std::collections::HashSet<u32>) -> usize {
        if pids.is_empty() {
            return 0;
        }
        let mut escondidas = 0;
        for janela in enumerar_janelas() {
            if !janela.visivel || !pids.contains(&janela.pid) {
                continue;
            }
            if !ainda_do_pid(janela.hwnd, janela.pid) {
                continue;
            }
            // SAFETY: HWND revalidado como janela visivel do pid;
            // SW_HIDE nao ativa nem rouba foco.
            let _ = unsafe { ShowWindow(janela.hwnd, SW_HIDE) };
            // Conta so sucesso conferido: ShowWindow devolve a
            // visibilidade anterior, nao se escondeu.
            // SAFETY: consulta de leitura.
            if !unsafe { IsWindowVisible(janela.hwnd) }.as_bool() {
                escondidas += 1;
            }
        }
        escondidas
    }

    pub(super) fn esconder_janelas_do_executavel(
        lower: &str,
        preservar: &std::collections::HashSet<u32>,
    ) -> usize {
        let pids: std::collections::HashSet<u32> = crate::listar_processos()
            .into_iter()
            .filter(|p| p.nome.to_lowercase() == lower && !preservar.contains(&p.pid))
            .map(|p| p.pid)
            .collect();
        esconder_janelas_dos_pids(&pids)
    }

    pub(super) fn fechar_educado(pid: u32) -> bool {
        // Pedido educado tambem para janela visivel sem titulo e
        // para janela escondida com titulo do processo: antes so
        // visivel com titulo recebia, e o resto ia direto para o
        // encerrar sem chance de salvar.
        let janelas: Vec<JanelaColetada> = enumerar_janelas()
            .into_iter()
            .filter(|j| j.pid == pid && (j.visivel || j.tem_titulo))
            .collect();
        if janelas.is_empty() {
            return false;
        }
        let mut alguma = false;
        let mut todas_responderam = true;
        for janela in janelas {
            if !ainda_do_pid(janela.hwnd, pid) {
                continue;
            }
            alguma = true;
            // SAFETY: HWND revalidado como janela do pid agora;
            // timeout com SMTO_ABORTIFHUNG nao segura em janela
            // travada.
            let respondeu = unsafe {
                SendMessageTimeoutW(
                    janela.hwnd,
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
        alguma && todas_responderam
    }
}
