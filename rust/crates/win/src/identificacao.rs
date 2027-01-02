//! Sinais ao vivo para identificar processos: título da janela,
//! jogo que a Steam declara rodando, pids que são serviço e
//! manifestos de jogos EA instalados. Só leitura, erro vira vazio.

use std::collections::{HashMap, HashSet};

/// Título da janela visível de cada pid (o maior título, se houver
/// várias janelas do mesmo processo).
pub fn titulos_janelas() -> HashMap<u32, String> {
    #[cfg(windows)]
    {
        imp::titulos_janelas()
    }
    #[cfg(not(windows))]
    {
        HashMap::new()
    }
}

/// AppID que a Steam declara rodando (`RunningAppID` no registro),
/// 0/None quando nenhum jogo está rodando pela Steam.
pub fn steam_app_rodando() -> Option<u32> {
    #[cfg(windows)]
    {
        imp::steam_app_rodando()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Pids que são serviço do Windows (nunca aparecem para fechar).
/// `None` quando a leitura falhou: falha nunca vira lista vazia
/// ("ninguém é serviço" fecharia serviço de verdade).
pub fn pids_servicos() -> Option<HashSet<u32>> {
    pids_servicos_validado()
}

/// Igual a `pids_servicos`, mas `None` quando a leitura falhou:
/// lista vazia por falha não pode virar "ninguém é serviço".
/// Cache de 5 segundos: a foto de processos roda em ciclo curto
/// (limitador) e enumerar o SCM toda vez pesaria; serviço novo
/// na janela do cache ainda cai em sessão 0/sistema na régua de
/// identidade.
pub fn pids_servicos_validado() -> Option<HashSet<u32>> {
    pids_servicos_identidade().map(|cache| cache.into_iter().map(|(pid, _)| pid).collect())
}

/// Serviços como (pid, hora de criação): pid reusado dentro da
/// janela do cache não herda o rótulo de serviço. `None` quando
/// a leitura falhou.
pub fn pids_servicos_identidade() -> Option<HashSet<(u32, u64)>> {
    #[cfg(windows)]
    {
        imp::pids_servicos_identidade()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Conteúdo dos `__Installer\installerdata.xml` dos jogos EA
/// instalados (pastas vindas do registro da EA). Quem interpreta é
/// o núcleo (`ler_installerdata_ea`).
pub fn manifestos_ea_instalados() -> Vec<String> {
    #[cfg(windows)]
    {
        imp::manifestos_ea_instalados()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::{HashMap, HashSet};

    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Services::{
        CloseServiceHandle, EnumServicesStatusExW, OpenSCManagerW, ENUM_SERVICE_STATUS_PROCESSW,
        SC_ENUM_PROCESS_INFO, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE,
        SERVICE_STATE_ALL, SERVICE_WIN32,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    };

    use crate::comum::{pcwstr, texto_de_largo, texto_largo};

    unsafe extern "system" fn coletar_titulo(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam é o ponteiro para o HashMap vivo em
        // titulos_janelas; callback roda na mesma thread.
        let mapa = unsafe { &mut *(lparam.0 as *mut HashMap<u32, String>) };
        // SAFETY: hwnd é a janela enumerada; consultas só leem.
        let visivel = unsafe { IsWindowVisible(hwnd).as_bool() };
        if visivel {
            // SAFETY: idem.
            let tamanho = unsafe { GetWindowTextLengthW(hwnd) };
            if tamanho > 0 {
                // Teto: titulo absurdo nao aloca sem limite.
                let mut buffer = vec![0u16; (tamanho as usize).min(1024) + 1];
                // SAFETY: buffer tem tamanho+1 posições vivas.
                let lidos = unsafe { GetWindowTextW(hwnd, &mut buffer) };
                if lidos > 0 {
                    let titulo = texto_de_largo(&buffer[..lidos as usize]);
                    let mut pid: u32 = 0;
                    // SAFETY: pid vivo na pilha.
                    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
                    if pid != 0 && !titulo.trim().is_empty() {
                        let atual = mapa.entry(pid).or_default();
                        if titulo.len() > atual.len() {
                            *atual = titulo;
                        }
                    }
                }
            }
        }
        BOOL(1)
    }

    pub(super) fn titulos_janelas() -> HashMap<u32, String> {
        let mut mapa: HashMap<u32, String> = HashMap::new();
        // SAFETY: ponteiro para mapa vivo até EnumWindows voltar.
        let _ = unsafe {
            EnumWindows(
                Some(coletar_titulo),
                LPARAM(&mut mapa as *mut HashMap<u32, String> as isize),
            )
        };
        mapa
    }

    struct ChaveGuard(HKEY);
    impl Drop for ChaveGuard {
        fn drop(&mut self) {
            // SAFETY: chave aberta por RegOpenKeyExW, dono único.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    fn abrir(raiz: HKEY, subchave: &str) -> Option<ChaveGuard> {
        let texto = texto_largo(subchave);
        let mut chave = HKEY::default();
        // SAFETY: texto vivo; chave recebe o handle.
        let ok = unsafe { RegOpenKeyExW(raiz, pcwstr(&texto), None, KEY_READ, &mut chave) };
        ok.is_ok().then_some(ChaveGuard(chave))
    }

    fn ler_dword(chave: HKEY, nome: &str) -> Option<u32> {
        let nome = texto_largo(nome);
        let mut tipo = REG_VALUE_TYPE::default();
        let mut valor: u32 = 0;
        let mut tamanho: u32 = 4;
        // SAFETY: buffers vivos; tamanho diz 4 bytes.
        let ok = unsafe {
            RegQueryValueExW(
                chave,
                pcwstr(&nome),
                None,
                Some(&mut tipo),
                Some((&mut valor as *mut u32).cast::<u8>()),
                Some(&mut tamanho),
            )
        };
        (ok.is_ok() && tamanho == 4).then_some(valor)
    }

    fn ler_texto(chave: HKEY, nome: &str) -> Option<String> {
        let nome = texto_largo(nome);
        let mut tipo = REG_VALUE_TYPE::default();
        let mut tamanho: u32 = 0;
        // SAFETY: consulta de tamanho sem buffer.
        let consulta = unsafe {
            RegQueryValueExW(
                chave,
                pcwstr(&nome),
                None,
                Some(&mut tipo),
                None,
                Some(&mut tamanho),
            )
        };
        if consulta.is_err() || tamanho == 0 || tamanho > 64 * 1024 {
            return None;
        }
        let mut buffer = vec![0u8; tamanho as usize];
        // SAFETY: buffer do tamanho reportado, vivo na chamada.
        let leitura = unsafe {
            RegQueryValueExW(
                chave,
                pcwstr(&nome),
                None,
                Some(&mut tipo),
                Some(buffer.as_mut_ptr()),
                Some(&mut tamanho),
            )
        };
        if leitura.is_err() {
            return None;
        }
        let usados = (tamanho as usize).min(buffer.len());
        let texto: Vec<u16> = buffer[..usados]
            .chunks_exact(2)
            .map(|par| u16::from_le_bytes([par[0], par[1]]))
            .collect();
        let valor = texto_de_largo(&texto);
        (!valor.trim().is_empty()).then_some(valor)
    }

    pub(super) fn steam_app_rodando() -> Option<u32> {
        let chave = abrir(HKEY_CURRENT_USER, r"Software\Valve\Steam")?;
        match ler_dword(chave.0, "RunningAppID") {
            Some(appid) if appid > 0 => Some(appid),
            _ => None,
        }
    }

    pub(super) fn pids_servicos_identidade() -> Option<HashSet<(u32, u64)>> {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        static CACHE: Mutex<Option<(Instant, HashSet<(u32, u64)>)>> = Mutex::new(None);
        if let Ok(guarda) = CACHE.lock() {
            if let Some((quando, pids)) = &*guarda {
                if quando.elapsed() < Duration::from_secs(5) {
                    return Some(pids.clone());
                }
            }
        }
        let resultado = pids_servicos_sem_cache();
        if let Some(pids) = &resultado {
            if let Ok(mut guarda) = CACHE.lock() {
                *guarda = Some((Instant::now(), pids.clone()));
            }
        }
        resultado
    }

    fn pids_servicos_sem_cache() -> Option<HashSet<(u32, u64)>> {
        // SAFETY: sem máquina/grupo nomeados (local), só conectar e
        // enumerar; handle fechado ao sair.
        let gerenciador = unsafe {
            OpenSCManagerW(
                None,
                None,
                SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
            )
        };
        let Ok(gerenciador) = gerenciador else {
            return None;
        };
        // Enumera com buffer que cresce de verdade: lista que
        // cresce entre perguntar e ler (retomar != 0 ou erro de
        // buffer) repete com buffer maior, sem resetar o retomar
        // no meio de uma enumeracao parcial fingindo completa.
        let mut buffer: Vec<u8> = Vec::new();
        let mut devolvidos: u32 = 0;
        let mut enumerou = false;
        for _ in 0..8 {
            let mut necessarios: u32 = 0;
            let mut retomar: u32 = 0;
            if buffer.is_empty() {
                // SAFETY: chamada sem buffer pergunta o tamanho.
                let _ = unsafe {
                    EnumServicesStatusExW(
                        gerenciador,
                        SC_ENUM_PROCESS_INFO,
                        SERVICE_WIN32,
                        SERVICE_STATE_ALL,
                        None,
                        &mut necessarios,
                        &mut devolvidos,
                        Some(&mut retomar),
                        None,
                    )
                };
                if necessarios == 0 {
                    break;
                }
                buffer = vec![0u8; necessarios as usize];
            }
            devolvidos = 0;
            retomar = 0;
            // SAFETY: buffer do tamanho pedido; estruturas lidas só
            // dentro dele, com read_unaligned.
            let ok = unsafe {
                EnumServicesStatusExW(
                    gerenciador,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    Some(&mut buffer),
                    &mut necessarios,
                    &mut devolvidos,
                    Some(&mut retomar),
                    None,
                )
            };
            if ok.is_ok()
                && crate::puro::enum_servicos_valida(
                    buffer.len() as u32,
                    devolvidos,
                    retomar,
                )
            {
                enumerou = true;
                break;
            }
            // Cresceu: buffer maior e enumera do zero (retomar de
            // enumeracao parcial nao se aproveita como completa).
            match crate::puro_ui::proximo_buffer_servicos(necessarios, buffer.len()) {
                Some(novo) => buffer = vec![0u8; novo],
                None => break,
            }
        }
        if !enumerou {
            // SAFETY: handle do OpenSCManagerW, fechado uma vez.
            let _ = unsafe { CloseServiceHandle(gerenciador) };
            return None;
        }
        let mut pids = HashSet::new();
        {
            let tamanho_item = std::mem::size_of::<ENUM_SERVICE_STATUS_PROCESSW>();
            for i in 0..devolvidos as usize {
                let inicio = i * tamanho_item;
                if inicio + tamanho_item > buffer.len() {
                    // Buffer menor que o devolvido: leitura quebrada.
                    // SAFETY: idem.
                    let _ = unsafe { CloseServiceHandle(gerenciador) };
                    return None;
                }
                // SAFETY: item inteiro dentro do buffer preenchido
                // pelo Windows; read_unaligned pelo alinhamento.
                let item = unsafe {
                    std::ptr::read_unaligned(
                        buffer.as_ptr().add(inicio)
                            as *const ENUM_SERVICE_STATUS_PROCESSW,
                    )
                };
                let pid = item.ServiceStatusProcess.dwProcessId;
                if pid > 0 {
                    // Hora de criacao junto: identidade, nao pid solto.
                    // Sem criacao legivel, o pid nao entra no cache
                    // (quem decide trata como desconhecido pela
                    // sessao/sistema, nao como servico confirmado).
                    if let Some(handle) = crate::comum::abrir_processo_query(pid) {
                        let (_, criado) =
                            crate::processos::imp::tempos_de_handle(handle.get());
                        if let Some(criado) = criado {
                            pids.insert((pid, criado));
                        }
                    }
                }
            }
        }
        // SAFETY: handle do OpenSCManagerW, fechado uma vez.
        let _ = unsafe { CloseServiceHandle(gerenciador) };
        // Maquina ligada sempre tem servico rodando: conjunto vazio
        // e leitura quebrada, nao "ninguem e servico".
        if pids.is_empty() {
            None
        } else {
            Some(pids)
        }
    }

    pub(super) fn manifestos_ea_instalados() -> Vec<String> {
        let mut manifestos = Vec::new();
        let mut vistos: HashSet<String> = HashSet::new();
        for raiz in [
            r"SOFTWARE\WOW6432Node\EA Games",
            r"SOFTWARE\EA Games",
            r"SOFTWARE\WOW6432Node\Origin Games",
            r"SOFTWARE\Origin Games",
        ] {
            let Some(chave) = abrir(HKEY_LOCAL_MACHINE, raiz) else {
                continue;
            };
            for indice in 0..512u32 {
                // Nome de subchave longo: buffer que cresce em vez
                // de parar a enumeracao inteira no primeiro nome
                // que nao cabe.
                let mut nome = vec![0u16; 256];
                let sub = loop {
                    let mut tamanho = nome.len() as u32;
                    // SAFETY: buffer vivo; tamanho entra como
                    // capacidade e sai como usado.
                    let ok = unsafe {
                        RegEnumKeyExW(
                            chave.0,
                            indice,
                            Some(windows::core::PWSTR(nome.as_mut_ptr())),
                            &mut tamanho,
                            None,
                            None,
                            None,
                            None,
                        )
                    };
                    match ok.0 {
                        0 => {
                            break Some(
                                texto_de_largo(&nome[..(tamanho as usize).min(nome.len())]),
                            );
                        }
                        234 if nome.len() < 4096 => {
                            // ERROR_MORE_DATA: cresce e tenta o mesmo indice.
                            nome.resize(nome.len() * 2, 0);
                        }
                        // 259 = ERROR_NO_MORE_ITEMS (acabou); outro
                        // erro tambem para esta raiz.
                        _ => break None,
                    }
                };
                let Some(sub) = sub else {
                    break;
                };
                let Some(subchave) = abrir(HKEY_LOCAL_MACHINE, &format!("{raiz}\\{sub}"))
                else {
                    continue;
                };
                if let Some(pasta) = ler_texto(subchave.0, "Install Dir") {
                    let caminho =
                        std::path::Path::new(pasta.trim()).join("__Installer").join("installerdata.xml");
                    // WOW64 e 64 bits apontam para a mesma pasta:
                    // manifesto entra uma vez so.
                    if !vistos.insert(crate::puro_ui::chave_caminho(
                        &caminho.to_string_lossy(),
                    )) {
                        continue;
                    }
                    // Teto ANTES de ler: arquivo gigante nao entra
                    // inteiro na memoria para ser descartado depois.
                    let tamanho = std::fs::metadata(&caminho).map(|m| m.len()).unwrap_or(u64::MAX);
                    if tamanho > 1024 * 1024 {
                        continue;
                    }
                    use std::io::Read as _;
                    let lido = std::fs::File::open(&caminho).and_then(|f| {
                        let mut texto = String::new();
                        f.take(1024 * 1024 + 1).read_to_string(&mut texto)?;
                        Ok(texto)
                    });
                    if let Ok(xml) = lido {
                        if xml.len() <= 1024 * 1024 {
                            manifestos.push(xml);
                        }
                    }
                }
            }
        }
        manifestos
    }
}
