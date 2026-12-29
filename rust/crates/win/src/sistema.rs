//! Sistema: RAM, nucleos, Lixeira, instancia unica e editora do
//! executavel. Equivale a `ram_status`, `nucleos_fisicos`,
//! `_enviar_para_lixeira`, `single_instance` e `publisher_of` do Python.

use std::path::Path;

use crate::RamStatus;

/// Foto da RAM da maquina; `None` se o Windows recusar a leitura.
pub fn ram_status() -> Option<RamStatus> {
    #[cfg(windows)]
    {
        imp::ram_status()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Nucleos fisicos de verdade (`RelationProcessorCore`), com cache igual
/// ao Python. `None` quando nao da para detectar: ai quem chama usa as
/// threads logicas e diz isso.
pub fn nucleos_fisicos() -> Option<u32> {
    #[cfg(windows)]
    {
        imp::nucleos_fisicos()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Processadores logicos (threads) que o sistema enxerga. Funciona em
/// qualquer plataforma, via biblioteca padrao.
pub fn nucleos_logicos() -> Option<u32> {
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get() as u32)
}

/// Manda arquivos/pastas para a Lixeira do Windows, recuperavel: e o
/// mesmo excluir do Explorador, com desfazer, nunca apagar permanente.
/// Sem confirmacao nem janela de erro do Windows, porque quem pergunta e
/// avisa e o Modo Foco. `false` se o Windows recusar ou a lista for
/// vazia; quem chama mantem tudo como esta, sem cair para exclusao
/// definitiva escondida.
pub fn enviar_para_lixeira<P: AsRef<Path>>(caminhos: &[P]) -> bool {
    #[cfg(windows)]
    {
        imp::enviar_para_lixeira(caminhos)
    }
    #[cfg(not(windows))]
    {
        let _ = caminhos;
        false
    }
}

/// Guarda da instancia unica: enquanto o valor viver, este processo e o
/// Modo Foco aberto. Derrubar o valor libera o mutex `ModoFocoUnico`.
pub struct InstanciaUnica {
    #[cfg(windows)]
    _handle: Option<crate::comum::HandleGuard>,
    #[cfg(not(windows))]
    _privado: (),
}

/// Tenta virar a instancia unica (mutex `ModoFocoUnico`, o mesmo nome do
/// Python). Espera ate 3 segundos se outra instancia estiver fechando,
/// para nao brigar com a reabertura do atualizador. `None` se ja existe
/// um Modo Foco aberto; quem chama decide avisar a outra instancia (o
/// Python deixa o arquivo `mostrar-janela.txt` e sai).
///
/// Fora do Windows devolve sempre a guarda, como o Python fora do `nt`.
pub fn instancia_unica() -> Option<InstanciaUnica> {
    #[cfg(windows)]
    {
        imp::instancia_unica()
    }
    #[cfg(not(windows))]
    {
        Some(InstanciaUnica { _privado: () })
    }
}

/// Editora do aplicativo (`CompanyName` da informacao de versao do
/// arquivo), com cache por caminho igual ao Python. Vazio quando nao da
/// para ler.
pub fn editora_de(caminho: &str) -> String {
    #[cfg(windows)]
    {
        imp::editora_de(caminho)
    }
    #[cfg(not(windows))]
    {
        let _ = caminho;
        String::new()
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND};
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, GlobalMemoryStatusEx, MEMORYSTATUSEX,
        RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FO_DELETE, SHFILEOPSTRUCTW,
    };

    use super::InstanciaUnica;
    use crate::comum::{pcwstr, texto_de_largo, texto_largo, HandleGuard};
    use crate::puro::contar_nucleos_fisicos_ex;
    use crate::RamStatus;

    pub(super) fn ram_status() -> Option<RamStatus> {
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `status` e a estrutura viva com dwLength preenchido,
        // como a API pede.
        unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
        let gb = 1024.0 * 1024.0 * 1024.0;
        let total = status.ullTotalPhys as f64 / gb;
        let livre = status.ullAvailPhys as f64 / gb;
        Some(RamStatus {
            total_gb: total,
            usado_gb: total - livre,
            livre_gb: livre,
            carga_percent: status.dwMemoryLoad,
        })
    }

    pub(super) fn nucleos_fisicos() -> Option<u32> {
        static CACHE: OnceLock<Option<u32>> = OnceLock::new();
        *CACHE.get_or_init(detectar_nucleos_fisicos)
    }

    fn detectar_nucleos_fisicos() -> Option<u32> {
        let mut tamanho: u32 = 0;
        // SAFETY: buffer nulo pergunta o tamanho necessario; o erro
        // esperado (buffer pequeno) e ignorado, so `tamanho` importa.
        let _ = unsafe {
            GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut tamanho)
        };
        if tamanho == 0 {
            return None;
        }
        let mut buffer = vec![0u8; tamanho as usize];
        // SAFETY: `buffer` tem `tamanho` bytes e vive ate a chamada
        // terminar; o Windows escreve as entradas de tamanho variavel
        // dentro dele e atualiza `tamanho` com o que usou.
        unsafe {
            GetLogicalProcessorInformationEx(
                RelationProcessorCore,
                Some(
                    buffer
                        .as_mut_ptr()
                        .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>(),
                ),
                &mut tamanho,
            )
        }
        .ok()?;
        let usados = (tamanho as usize).min(buffer.len());
        let contagem = contar_nucleos_fisicos_ex(&buffer[..usados]);
        if contagem >= 1 {
            Some(contagem)
        } else {
            None
        }
    }

    pub(super) fn enviar_para_lixeira<P: AsRef<Path>>(caminhos: &[P]) -> bool {
        if caminhos.is_empty() {
            return false;
        }
        // Lista de caminhos absolutos separados por nulo e fechada com
        // nulo duplo, como o Windows pede. O buffer vive ate a chamada
        // terminar.
        let mut origem: Vec<u16> = Vec::new();
        for caminho in caminhos {
            let absoluto = match std::path::absolute(caminho.as_ref()) {
                Ok(absoluto) => absoluto,
                Err(_) => return false,
            };
            let texto = absoluto.to_string_lossy();
            origem.extend(texto.encode_utf16());
            origem.push(0);
        }
        origem.push(0);
        let mut operacao = SHFILEOPSTRUCTW {
            hwnd: HWND::default(),
            wFunc: FO_DELETE,
            pFrom: pcwstr(&origem),
            pTo: windows::core::PCWSTR::null(),
            // ALLOWUNDO e o que manda para a Lixeira em vez de apagar de
            // vez; o resto e nao mostrar confirmacao nem erro do Windows.
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
            fAnyOperationsAborted: windows::core::BOOL(0),
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: windows::core::PCWSTR::null(),
        };
        // SAFETY: `operacao` e a estrutura viva e `origem` (apontado por
        // pFrom) vive ate a chamada terminar, com a lista fechada em nulo
        // duplo como a API pede.
        let resultado = unsafe { SHFileOperationW(&mut operacao) };
        resultado == 0 && !operacao.fAnyOperationsAborted.as_bool()
    }

    pub(super) fn instancia_unica() -> Option<InstanciaUnica> {
        let nome = texto_largo("ModoFocoUnico");
        // 30 tentativas de 0,1s, igual ao Python: nao brigar com a
        // reabertura do atualizador.
        for tentativa in 0..30 {
            // SAFETY: `nome` e UTF-16 com terminador vivo durante a
            // chamada; o handle devolvido passa a ser dono do guard.
            let criado = unsafe { CreateMutexW(None, false, pcwstr(&nome)) };
            // SAFETY: GetLastError nao recebe ponteiros; e a forma de
            // saber se o mutex ja existia (a chamada "da certo" mesmo
            // assim, devolvendo o mutex existente).
            let erro = unsafe { GetLastError() };
            match criado {
                Ok(handle) if !handle.is_invalid() => {
                    if erro == ERROR_ALREADY_EXISTS {
                        // Outra instancia segura o mutex: fecha esta copia
                        // e espera um pouco antes de tentar de novo.
                        drop(HandleGuard(handle));
                        if tentativa < 29 {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                        continue;
                    }
                    return Some(InstanciaUnica {
                        _handle: Some(HandleGuard(handle)),
                    });
                }
                _ => {
                    // Falha que nao e "ja existe": nao bloquear a abertura
                    // por causa do mutex, como o Python (erro != 183
                    // devolve True).
                    return Some(InstanciaUnica { _handle: None });
                }
            }
        }
        None
    }

    pub(super) fn editora_de(caminho: &str) -> String {
        if caminho.is_empty() {
            return String::new();
        }
        static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(guard) = cache.lock() {
            if let Some(pronto) = guard.get(caminho) {
                return pronto.clone();
            }
        }
        let resultado = ler_editora(caminho);
        if let Ok(mut guard) = cache.lock() {
            guard.insert(caminho.to_string(), resultado.clone());
        }
        resultado
    }

    fn ler_editora(caminho: &str) -> String {
        let caminho_largo = texto_largo(caminho);
        // SAFETY: `caminho_largo` vive ate a chamada terminar; sem handle
        // de saida, como no Python.
        let tamanho = unsafe { GetFileVersionInfoSizeW(pcwstr(&caminho_largo), None) };
        if tamanho == 0 {
            return String::new();
        }
        let mut buffer = vec![0u8; tamanho as usize];
        // SAFETY: `buffer` tem `tamanho` bytes, o tamanho que a chamada
        // anterior reportou para este arquivo, e vive ate a chamada
        // terminar.
        let ok = unsafe {
            GetFileVersionInfoW(
                pcwstr(&caminho_largo),
                None,
                tamanho,
                buffer.as_mut_ptr().cast(),
            )
        }
        .is_ok();
        if !ok {
            return String::new();
        }
        // Traducao (idioma + pagina de codigo) para montar a chave do
        // CompanyName, igual ao Python.
        let Some((traducao, _)) = consultar_versao(&buffer, r"\VarFileInfo\Translation") else {
            return String::new();
        };
        if traducao.len() < 4 {
            return String::new();
        }
        let idioma = u16::from_le_bytes([traducao[0], traducao[1]]);
        let pagina = u16::from_le_bytes([traducao[2], traducao[3]]);
        let chave = format!(r"\StringFileInfo\{idioma:04x}{pagina:04x}\CompanyName");
        let Some((bytes, caracteres)) = consultar_versao(&buffer, &chave) else {
            return String::new();
        };
        let texto: Vec<u16> = bytes
            .chunks_exact(2)
            .take(caracteres)
            .map(|par| u16::from_le_bytes([par[0], par[1]]))
            .collect();
        texto_de_largo(&texto).trim().to_string()
    }

    /// `VerQueryValueW` devolvendo uma copia dos bytes apontados e o
    /// comprimento reportado (em caracteres, para texto; em bytes, para a
    /// traducao). `None` se a chave nao existir ou apontar para fora do
    /// buffer de versao.
    fn consultar_versao(buffer: &[u8], chave: &str) -> Option<(Vec<u8>, usize)> {
        let chave_larga = texto_largo(chave);
        let mut ponteiro: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut comprimento: u32 = 0;
        // SAFETY: `buffer` e o bloco de versao vivo e `chave_larga` vive
        // ate a chamada terminar; em caso de sucesso o Windows escreve em
        // `ponteiro` um endereco dentro de `buffer` e o comprimento dele.
        let ok = unsafe {
            VerQueryValueW(
                buffer.as_ptr().cast(),
                pcwstr(&chave_larga),
                &mut ponteiro,
                &mut comprimento,
            )
        }
        .as_bool();
        if !ok || ponteiro.is_null() || comprimento == 0 {
            return None;
        }
        // O comprimento vem em caracteres para texto e em bytes para a
        // traducao; copiar no maximo o dobro (UTF-16) sem sair do buffer.
        let inicio = (ponteiro as usize).checked_sub(buffer.as_ptr() as usize)?;
        let disponivel = buffer.len().checked_sub(inicio)?;
        let copiar = ((comprimento as usize).saturating_mul(2)).min(disponivel);
        let bytes = buffer.get(inicio..inicio + copiar)?.to_vec();
        Some((bytes, comprimento as usize))
    }

    pub(super) fn abrir_caminho(caminho: &str, pasta_trabalho: Option<&Path>) -> bool {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        if caminho.trim().is_empty() {
            return false;
        }
        let operacao = texto_largo("open");
        let alvo = texto_largo(caminho);
        let pasta = pasta_trabalho.map(|p| texto_largo(&p.to_string_lossy()));
        // SAFETY: textos UTF-16 vivos durante a chamada; sem janela dona
        // nem parametros, como o os.startfile do Python.
        let resultado = unsafe {
            ShellExecuteW(
                None,
                pcwstr(&operacao),
                pcwstr(&alvo),
                windows::core::PCWSTR::null(),
                pasta
                    .as_ref()
                    .map_or(windows::core::PCWSTR::null(), |p| pcwstr(p)),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW devolve valor > 32 em caso de sucesso.
        resultado.0 as isize > 32
    }

    pub(super) fn pasta_area_trabalho() -> Option<std::path::PathBuf> {
        use windows::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_VALUE_TYPE,
        };
        let subchave = texto_largo(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders",
        );
        let mut chave = HKEY::default();
        // SAFETY: `subchave` vivo durante a chamada; `chave` recebe o
        // handle aberto e e fechado abaixo em qualquer saida.
        let aberta = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                pcwstr(&subchave),
                None,
                KEY_READ,
                &mut chave,
            )
        };
        if aberta.is_err() {
            return None;
        }
        let nome = texto_largo("Desktop");
        let mut tipo = REG_VALUE_TYPE::default();
        let mut tamanho: u32 = 0;
        // SAFETY: consulta de tamanho primeiro, sem buffer; `nome`,
        // `tipo` e `tamanho` vivos durante a chamada.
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
        let mut caminho: Option<std::path::PathBuf> = None;
        if consulta.is_ok() && tamanho > 0 {
            let mut buffer = vec![0u8; tamanho as usize];
            // SAFETY: `buffer` tem o tamanho reportado e vive ate a
            // chamada terminar; `tamanho` e atualizado com o usado.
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
            if leitura.is_ok() {
                let usados = (tamanho as usize).min(buffer.len());
                let texto: Vec<u16> = buffer[..usados]
                    .chunks_exact(2)
                    .map(|par| u16::from_le_bytes([par[0], par[1]]))
                    .collect();
                let bruto = texto_de_largo(&texto);
                let expandido = expandir_variaveis(&bruto);
                if !expandido.trim().is_empty() {
                    caminho = Some(std::path::PathBuf::from(expandido));
                }
            }
        }
        // SAFETY: `chave` veio de RegOpenKeyExW e nao e usada depois.
        let _ = unsafe { RegCloseKey(chave) };
        caminho
    }

    /// Expande %VARIAVEL% com o ambiente do processo, como o
    /// os.path.expandvars do Python. Variavel desconhecida fica como esta.
    fn expandir_variaveis(texto: &str) -> String {
        let mut saida = String::new();
        let mut resto = texto;
        while let Some(inicio) = resto.find('%') {
            saida.push_str(&resto[..inicio]);
            let depois = &resto[inicio + 1..];
            match depois.find('%') {
                Some(fim) if fim > 0 => {
                    let nome = &depois[..fim];
                    match std::env::var(nome) {
                        Ok(valor) => saida.push_str(&valor),
                        Err(_) => {
                            saida.push('%');
                            saida.push_str(nome);
                            saida.push('%');
                        }
                    }
                    resto = &depois[fim + 1..];
                }
                _ => {
                    saida.push('%');
                    resto = depois;
                }
            }
        }
        saida.push_str(resto);
        saida
    }
}

/// Abre um caminho (programa, arquivo ou endereco https) do jeito do
/// Explorador, sem esperar fechar. Equivale ao `os.startfile` e ao
/// `webbrowser.open` do Python. `false` se o Windows recusar.
pub fn abrir_caminho(caminho: &str, pasta_trabalho: Option<&Path>) -> bool {
    #[cfg(windows)]
    {
        imp::abrir_caminho(caminho, pasta_trabalho)
    }
    #[cfg(not(windows))]
    {
        let _ = (caminho, pasta_trabalho);
        false
    }
}

/// Pasta da Area de Trabalho de verdade (registro Shell Folders, com
/// %USERPROFILE% expandido), igual ao `desktop_dir` do Python: pode
/// morar no OneDrive, nao so em ~/Desktop.
pub fn pasta_area_trabalho() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        imp::pasta_area_trabalho()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Pasta dos atalhos fixados na barra de tarefas, igual ao Python:
/// %APPDATA%\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar.
pub fn pasta_atalhos_fixados() -> Option<std::path::PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    if appdata.is_empty() {
        return None;
    }
    Some(
        std::path::PathBuf::from(appdata)
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("TaskBar"),
    )
}
