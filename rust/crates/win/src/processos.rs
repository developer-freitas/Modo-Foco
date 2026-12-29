//! Processos: listar, ler caminho/memoria/sessao/conta/linha de
//! comando/CPU de um processo e encerrar. Equivale a `list_processes`,
//! `process_path`, `process_memory`, `process_session`,
//! `process_is_system`, `process_command_line`, `process_cpu_seconds` e
//! `terminate` do Python.

use crate::Processo;

/// Lista os processos rodando (pid > 4, igual ao Python: 0 e 4 sao o
/// sistema ocioso e o System). Processo que nao da para abrir entra com
/// os campos incertos vazios/`None`, nunca derruba a lista.
///
/// A linha de comando so e lida do `msedgewebview2.exe`, como no Python:
/// e dela que sai o dono do WebView2, e ler de todo mundo custaria uma
/// chamada ao ntdll por processo a cada ciclo.
pub fn listar_processos() -> Vec<Processo> {
    #[cfg(windows)]
    {
        imp::listar_processos()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Caminho completo do executavel; vazio quando nao da para ler.
pub fn caminho_processo(pid: u32) -> String {
    #[cfg(windows)]
    {
        imp::com_handle_query(pid, imp::caminho_de_handle).unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        String::new()
    }
}

/// Memoria residente (working set) em MiB; 0 quando nao da para ler.
pub fn memoria_processo_mb(pid: u32) -> f64 {
    #[cfg(windows)]
    {
        imp::com_handle_query(pid, imp::memoria_de_handle).unwrap_or(0.0)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        0.0
    }
}

/// Sessao do Windows do processo: 0 = servicos, 1+ = usuario logado.
/// `None` quando nao da para saber (na duvida, nao mexe).
pub fn sessao_processo(pid: u32) -> Option<u32> {
    #[cfg(windows)]
    {
        imp::sessao_processo(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// `Some(true)` se roda como SYSTEM, `Some(false)` se e conta de usuario,
/// `None` quando nao da para saber.
pub fn processo_e_sistema(pid: u32) -> Option<bool> {
    #[cfg(windows)]
    {
        imp::com_handle_query(pid, imp::sistema_de_handle).flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Linha de comando completa do processo; vazio quando nao da para ler.
pub fn linha_comando_processo(pid: u32) -> String {
    #[cfg(windows)]
    {
        imp::com_handle_query(pid, imp::linha_comando_de_handle).unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        String::new()
    }
}

/// Tempo de CPU acumulado (kernel + usuario) em segundos; `None` quando
/// nao da para ler.
pub fn cpu_segundos_processo(pid: u32) -> Option<f64> {
    #[cfg(windows)]
    {
        imp::com_handle_query(pid, imp::cpu_de_handle).flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Encerra o processo na marra (`TerminateProcess`). Para fechar com
/// chance de salvar trabalho, use [`crate::fechar_educado`] antes.
/// `false` se o Windows recusar (protegido, elevado, ja fechado).
pub fn encerrar(pid: u32) -> bool {
    #[cfg(windows)]
    {
        imp::encerrar(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{FILETIME, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcessToken, QueryFullProcessImageNameW, TerminateProcess,
        PROCESS_NAME_WIN32, PROCESS_TERMINATE,
    };

    use crate::comum::{
        abrir_processo, abrir_processo_query, nt_consultar, texto_de_largo, HandleGuard,
        CLASSE_LINHA_COMANDO,
    };
    use crate::puro::sid_e_sistema;
    use crate::Processo;

    /// Abre o handle de consulta uma vez e aplica a leitura nele.
    pub(super) fn com_handle_query<T>(pid: u32, leitura: fn(HANDLE) -> T) -> Option<T> {
        let handle = abrir_processo_query(pid)?;
        Some(leitura(handle.get()))
    }

    pub(super) fn listar_processos() -> Vec<Processo> {
        // SAFETY: snapshot de processos sem pid alvo (0); o handle
        // devolvido passa a ser dono do guard e fecha ao sair da funcao.
        let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
            Ok(handle) if !handle.is_invalid() => HandleGuard(handle),
            _ => return Vec::new(),
        };
        let mut resultado = Vec::new();
        let mut entrada = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: `entrada` e uma PROCESSENTRY32W viva com dwSize
        // preenchido, como a API pede; o snapshot e valido enquanto o
        // guard viver.
        let mut ok = unsafe { Process32FirstW(snapshot.get(), &mut entrada) }.is_ok();
        while ok {
            let pid = entrada.th32ProcessID;
            if pid > 4 {
                let nome = texto_de_largo(&entrada.szExeFile);
                let mut processo = Processo {
                    pid,
                    ppid: entrada.th32ParentProcessID,
                    nome,
                    sessao: sessao_processo(pid),
                    ..Default::default()
                };
                if let Some(handle) = abrir_processo_query(pid) {
                    let handle = handle.get();
                    processo.caminho = caminho_de_handle(handle);
                    processo.memoria_mb = memoria_de_handle(handle);
                    processo.sistema = sistema_de_handle(handle);
                    processo.cpu_segundos = cpu_de_handle(handle);
                    if processo.nome.eq_ignore_ascii_case("msedgewebview2.exe") {
                        processo.linha_comando = linha_comando_de_handle(handle);
                    }
                }
                resultado.push(processo);
            }
            // SAFETY: mesmo contrato da primeira chamada; `entrada` e
            // reaproveitada e o Windows reescreve os campos dela.
            ok = unsafe { Process32NextW(snapshot.get(), &mut entrada) }.is_ok();
        }
        resultado
    }

    pub(super) fn caminho_de_handle(handle: HANDLE) -> String {
        // 32768 caracteres e o teto de caminho longo do Windows, o mesmo
        // tamanho que o Python alocava.
        let mut buffer = vec![0u16; 32768];
        let mut tamanho = buffer.len() as u32;
        // SAFETY: `buffer` tem `tamanho` posicoes UTF-16 e vive ate a
        // chamada terminar; o Windows escreve no maximo isso e devolve em
        // `tamanho` quantos caracteres o caminho ocupa.
        let ok = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut tamanho,
            )
        }
        .is_ok();
        if !ok {
            return String::new();
        }
        let usados = (tamanho as usize).min(buffer.len());
        texto_de_largo(&buffer[..usados])
    }

    pub(super) fn memoria_de_handle(handle: HANDLE) -> f64 {
        let mut contadores = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        // SAFETY: `contadores` e a estrutura viva com cb preenchido; o
        // tamanho passado e o tamanho real dela.
        let ok = unsafe {
            GetProcessMemoryInfo(
                handle,
                &mut contadores,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
        }
        .is_ok();
        if ok {
            contadores.WorkingSetSize as f64 / (1024.0 * 1024.0)
        } else {
            0.0
        }
    }

    pub(super) fn sessao_processo(pid: u32) -> Option<u32> {
        let mut sessao: u32 = 0;
        // SAFETY: `sessao` e um u32 vivo; a API so escreve nele em caso de
        // sucesso.
        match unsafe { ProcessIdToSessionId(pid, &mut sessao) } {
            Ok(()) => Some(sessao),
            Err(_) => None,
        }
    }

    pub(super) fn sistema_de_handle(handle: HANDLE) -> Option<bool> {
        let mut token = HANDLE::default();
        // SAFETY: `token` e um HANDLE vivo na pilha; em caso de sucesso o
        // Windows escreve nele um handle de token que passa ao guard.
        unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) }.ok()?;
        if token.is_invalid() {
            return None;
        }
        let token = HandleGuard(token);
        // TokenUser: primeiro pergunta o tamanho, depois le.
        let mut tamanho: u32 = 0;
        // SAFETY: buffer nulo com tamanho 0 pergunta o tamanho necessario;
        // o erro esperado (buffer pequeno) e ignorado, so `tamanho`
        // importa aqui.
        let _ = unsafe {
            GetTokenInformation(token.get(), TokenUser, None, 0, &mut tamanho)
        };
        if tamanho == 0 {
            return None;
        }
        let mut buffer = vec![0u8; tamanho as usize];
        // SAFETY: `buffer` tem `tamanho` bytes e vive ate a chamada
        // terminar; o Windows escreve a estrutura TOKEN_USER e o SID
        // dentro dele.
        unsafe {
            GetTokenInformation(
                token.get(),
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                tamanho,
                &mut tamanho,
            )
        }
        .ok()?;
        if buffer.len() < std::mem::size_of::<TOKEN_USER>() {
            return None;
        }
        // SAFETY: o buffer tem pelo menos o tamanho de TOKEN_USER e foi
        // preenchido pelo Windows com essa estrutura; ler o ponteiro do
        // SID dela e o uso documentado. `read_unaligned` porque o Vec<u8>
        // nao garante alinhamento da estrutura.
        let usuario =
            unsafe { std::ptr::read_unaligned(buffer.as_ptr().cast::<TOKEN_USER>()) };
        let sid = usuario.User.Sid.0.cast::<u8>();
        if sid.is_null() {
            return None;
        }
        // O SID mora dentro do buffer; so le se couber inteiro nele.
        let inicio = (sid as usize).checked_sub(buffer.as_ptr() as usize)?;
        let bytes_sid = buffer.get(inicio..)?;
        Some(sid_e_sistema(bytes_sid))
    }

    pub(super) fn linha_comando_de_handle(handle: HANDLE) -> String {
        // Classe 60 devolve um UNICODE_STRING (Length, MaximumLength,
        // Buffer) seguido do texto UTF-16 dentro do mesmo buffer.
        let Some(buffer) = nt_consultar(handle, CLASSE_LINHA_COMANDO) else {
            return String::new();
        };
        // Cabecalho: u16 + u16 + preenchimento ate o ponteiro (8 bytes em
        // 64 bits, 4 em 32 bits).
        let cabecalho = std::mem::size_of::<usize>() * 2;
        if buffer.len() < cabecalho {
            return String::new();
        }
        let comprimento = u16::from_le_bytes([buffer[0], buffer[1]]) as usize;
        // SAFETY: o buffer tem pelo menos o cabecalho do UNICODE_STRING;
        // ler o ponteiro Buffer dele (sem alinhamento garantido do Vec)
        // so para calcular o deslocamento dentro do proprio buffer.
        let ponteiro = unsafe {
            std::ptr::read_unaligned(
                buffer
                    .as_ptr()
                    .add(std::mem::size_of::<usize>())
                    .cast::<*const u16>(),
            )
        };
        if ponteiro.is_null() || comprimento == 0 {
            return String::new();
        }
        let Some(inicio) = (ponteiro as usize).checked_sub(buffer.as_ptr() as usize) else {
            return String::new();
        };
        let Some(fim) = inicio.checked_add(comprimento) else {
            return String::new();
        };
        let Some(bytes) = buffer.get(inicio..fim) else {
            return String::new();
        };
        let texto: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|par| u16::from_le_bytes([par[0], par[1]]))
            .collect();
        texto_de_largo(&texto)
    }

    pub(super) fn cpu_de_handle(handle: HANDLE) -> Option<f64> {
        let mut criacao = FILETIME::default();
        let mut saida = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut usuario = FILETIME::default();
        // SAFETY: os quatro FILETIME sao valores vivos na pilha; o Windows
        // so escreve neles em caso de sucesso.
        unsafe {
            GetProcessTimes(handle, &mut criacao, &mut saida, &mut kernel, &mut usuario)
        }
        .ok()?;
        let total = filetime_para_u64(kernel).saturating_add(filetime_para_u64(usuario));
        // FILETIME conta intervalos de 100 ns.
        Some(total as f64 / 10_000_000.0)
    }

    fn filetime_para_u64(tempo: FILETIME) -> u64 {
        ((tempo.dwHighDateTime as u64) << 32) | tempo.dwLowDateTime as u64
    }

    pub(super) fn encerrar(pid: u32) -> bool {
        let Some(handle) = abrir_processo(pid, PROCESS_TERMINATE) else {
            return false;
        };
        // SAFETY: o handle foi aberto com PROCESS_TERMINATE justamente
        // para esta chamada e continua vivo no guard.
        unsafe { TerminateProcess(handle.get(), 0) }.is_ok()
    }
}
