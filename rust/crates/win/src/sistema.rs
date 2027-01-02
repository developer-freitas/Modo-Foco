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
    let resultado = enviar_para_lixeira_detalhado(caminhos);
    resultado.restantes.is_empty() && !resultado.movidos.is_empty()
}

/// Resultado honesto da Lixeira: o que moveu e o que ficou.
/// Operacao parcial (parte move, parte falha) nao vira um
/// `false` que finge que nada aconteceu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResultadoLixeira {
    pub movidos: Vec<std::path::PathBuf>,
    pub restantes: Vec<std::path::PathBuf>,
}

/// Igual a [`enviar_para_lixeira`], declarando o parcial: cada
/// caminho e conferido depois (sumiu = moveu; continua la =
/// restante), um por vez, para um falhar sem esconder os outros.
pub fn enviar_para_lixeira_detalhado<P: AsRef<Path>>(caminhos: &[P]) -> ResultadoLixeira {
    #[cfg(windows)]
    {
        imp::enviar_para_lixeira_detalhado(caminhos)
    }
    #[cfg(not(windows))]
    {
        ResultadoLixeira {
            movidos: Vec::new(),
            restantes: caminhos.iter().map(|c| c.as_ref().to_path_buf()).collect(),
        }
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
    use windows::Win32::Storage::FileSystem::{
        GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_VALUE_TYPE,
    };
    use windows::Win32::UI::Shell::{
        SHFileOperationW, SHQueryRecycleBinW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
        FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW, SHQUERYRBINFO,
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

    /// O volume deste caminho recicla de verdade? Drive sem
    /// Lixeira (rede/removivel) ou com "nao mover para a Lixeira"
    /// (`NukeOnDelete`) faz o FOF_ALLOWUNDO apagar permanente em
    /// silencio. Na duvida, nao recicla: quem chama avisa e nada
    /// e apagado.
    fn volume_recicla(caminho_absoluto: &Path) -> bool {
        let texto = texto_largo(&caminho_absoluto.to_string_lossy());
        let mut raiz = vec![0u16; 512];
        // SAFETY: textos vivos; raiz recebe o ponto de montagem.
        if unsafe { GetVolumePathNameW(pcwstr(&texto), &mut raiz) }.is_err() {
            return false;
        }
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: raiz e o volume do caminho; info com cbSize.
        let consulta_ok =
            unsafe { SHQueryRecycleBinW(pcwstr(&raiz), &mut info) }.is_ok();
        crate::puro::lixeira_recicla(consulta_ok, apagar_direto_ligado(&raiz))
    }

    /// `NukeOnDelete` do volume no registro do usuario: 1 = apagar
    /// direto, sem passar pela Lixeira.
    fn apagar_direto_ligado(raiz: &[u16]) -> bool {
        let mut nome_volume = vec![0u16; 512];
        // SAFETY: raiz e o ponto de montagem; buffer recebe
        // "\\?\Volume{GUID}\".
        if unsafe { GetVolumeNameForVolumeMountPointW(pcwstr(raiz), &mut nome_volume) }
            .is_err()
        {
            return true;
        }
        let nome = texto_de_largo(&nome_volume);
        let Some(guid) = nome
            .split('{')
            .nth(1)
            .and_then(|resto| resto.split('}').next())
        else {
            return true;
        };
        let subchave = texto_largo(&format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{{{guid}}}"
        ));
        let mut chave = HKEY::default();
        // SAFETY: subchave viva; chave recebe o handle.
        if unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, pcwstr(&subchave), None, KEY_READ, &mut chave)
        }
        .is_err()
        {
            // Sem chave do volume: vale o padrao do Windows, que
            // recicla (a consulta a Lixeira ja confirmou o volume).
            return false;
        }
        let nome_valor = texto_largo("NukeOnDelete");
        let mut tipo = REG_VALUE_TYPE::default();
        let mut dado = [0u8; 4];
        let mut tamanho = dado.len() as u32;
        // SAFETY: buffers vivos do tamanho declarado.
        let leitura = unsafe {
            RegQueryValueExW(
                chave,
                pcwstr(&nome_valor),
                None,
                Some(&mut tipo),
                Some(dado.as_mut_ptr()),
                Some(&mut tamanho),
            )
        };
        // SAFETY: chave aberta acima, fechada uma vez.
        let _ = unsafe { RegCloseKey(chave) };
        leitura.is_ok() && tamanho == 4 && u32::from_le_bytes(dado) != 0
    }

    pub(super) fn enviar_para_lixeira_detalhado<P: AsRef<Path>>(
        caminhos: &[P],
    ) -> super::ResultadoLixeira {
        let mut resultado = super::ResultadoLixeira::default();
        for caminho in caminhos {
            let absoluto = match std::path::absolute(caminho.as_ref()) {
                Ok(absoluto) => absoluto,
                Err(_) => {
                    resultado.restantes.push(caminho.as_ref().to_path_buf());
                    continue;
                }
            };
            // Sem reciclagem neste volume, recusar sem apagar
            // nada: apagar permanente em silencio nunca. Esta
            // conferencia e a guarda de verdade; FOF_WANTNUKEWARNING
            // com FOF_NOCONFIRMATION era anulado, entao saiu.
            if !volume_recicla(&absoluto) || !absoluto.exists() {
                resultado.restantes.push(absoluto);
                continue;
            }
            let mut origem: Vec<u16> = absoluto
                .to_string_lossy()
                .encode_utf16()
                .chain([0, 0])
                .collect();
            let mut operacao = SHFILEOPSTRUCTW {
                hwnd: HWND::default(),
                wFunc: FO_DELETE,
                pFrom: pcwstr(&origem),
                pTo: windows::core::PCWSTR::null(),
                // ALLOWUNDO manda para a Lixeira; o resto e nao
                // mostrar confirmacao nem erro do Windows (quem
                // pergunta e avisa e o Modo Foco).
                fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0
                    as u16,
                fAnyOperationsAborted: windows::core::BOOL(0),
                hNameMappings: std::ptr::null_mut(),
                lpszProgressTitle: windows::core::PCWSTR::null(),
            };
            // SAFETY: `operacao` viva e `origem` (pFrom) viva ate a
            // chamada terminar, fechada em nulo duplo.
            let retorno = unsafe { SHFileOperationW(&mut operacao) };
            let _ = &mut origem;
            // Parcial declarado: sumiu do lugar = moveu, mesmo se
            // a operacao reportou erro depois; continua la =
            // restante, mesmo com retorno 0.
            if !absoluto.exists() {
                resultado.movidos.push(absoluto);
            } else {
                let _ = retorno;
                resultado.restantes.push(absoluto);
            }
        }
        resultado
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
        // Cache com teto e chave por tamanho+modificacao: arquivo
        // trocado no mesmo caminho nao herda editora antiga, e o
        // cache nao cresce para sempre.
        const TETO_CACHE: usize = 256;
        static CACHE: OnceLock<Mutex<(Vec<String>, HashMap<String, String>)>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new((Vec::new(), HashMap::new())));
        let (tamanho, modificado) = std::fs::metadata(caminho)
            .map(|m| {
                (
                    m.len(),
                    m.modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos() as u64)
                        .unwrap_or(0),
                )
            })
            .unwrap_or((0, 0));
        let chave = crate::puro_ui::chave_editora(caminho, tamanho, modificado);
        if let Ok(guard) = cache.lock() {
            if let Some(pronto) = guard.1.get(&chave) {
                return pronto.clone();
            }
        }
        let resultado = ler_editora(caminho);
        if let Ok(mut guard) = cache.lock() {
            let (ordem, mapa) = &mut *guard;
            if !mapa.contains_key(&chave) {
                while !crate::puro_ui::cache_editora_cabe(mapa.len(), TETO_CACHE) {
                    if ordem.is_empty() {
                        break;
                    }
                    let antiga = ordem.remove(0);
                    mapa.remove(&antiga);
                }
                ordem.push(chave.clone());
            }
            mapa.insert(chave, resultado.clone());
        }
        resultado
    }

    fn ler_editora(caminho: &str) -> String {
        let caminho_largo = texto_largo(caminho);
        // SAFETY: `caminho_largo` vive ate a chamada terminar; sem handle
        // de saida, como no Python.
        let tamanho = unsafe { GetFileVersionInfoSizeW(pcwstr(&caminho_largo), None) };
        if tamanho == 0 || tamanho > 1024 * 1024 {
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
        abrir_caminho_modo(caminho, pasta_trabalho, "", false)
    }

    /// Relanca um executavel: `argumentos` conhecidos (ex.:
    /// --no-startup-window do Edge) e, se `escondido`, SW_HIDE para
    /// nascer sem janela. Aplicativo que ignora o SW_HIDE e mostra
    /// janela mesmo assim e tratado por quem chama, vigiando e
    /// escondendo a janela nova.
    pub(super) fn abrir_caminho_modo(
        caminho: &str,
        pasta_trabalho: Option<&Path>,
        argumentos: &str,
        escondido: bool,
    ) -> bool {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
        if caminho.trim().is_empty() {
            return false;
        }
        let operacao = texto_largo("open");
        let alvo = texto_largo(caminho);
        let params = if argumentos.trim().is_empty() {
            None
        } else {
            Some(texto_largo(argumentos))
        };
        let pasta = pasta_trabalho.map(|p| texto_largo(&p.to_string_lossy()));
        // SAFETY: textos UTF-16 vivos durante a chamada; sem janela dona.
        let resultado = unsafe {
            ShellExecuteW(
                None,
                pcwstr(&operacao),
                pcwstr(&alvo),
                params
                    .as_ref()
                    .map_or(windows::core::PCWSTR::null(), |p| pcwstr(p)),
                pasta
                    .as_ref()
                    .map_or(windows::core::PCWSTR::null(), |p| pcwstr(p)),
                if escondido { SW_HIDE } else { SW_SHOWNORMAL },
            )
        };
        resultado.0 as isize > 32
    }

    /// Igual a [`abrir_caminho_modo`], devolvendo tambem o pid do
    /// processo criado (ShellExecuteEx com NOCLOSEPROCESS):
    /// quem relanca sem janela esconde a janela desse pid, nao
    /// a de copia nova aberta pela pessoa com o mesmo nome.
    /// `(true, None)` = abriu mas sem processo novo identificavel
    /// (instancia unica que recebeu o pedido, por exemplo).
    pub(super) fn abrir_caminho_modo_com_pid(
        caminho: &str,
        pasta_trabalho: Option<&Path>,
        argumentos: &str,
        escondido: bool,
    ) -> (bool, Option<u32>) {
        use windows::Win32::System::Threading::GetProcessId;
        use windows::Win32::UI::Shell::{
            ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
        if caminho.trim().is_empty() {
            return (false, None);
        }
        let operacao = texto_largo("open");
        let alvo = texto_largo(caminho);
        let params = if argumentos.trim().is_empty() {
            None
        } else {
            Some(texto_largo(argumentos))
        };
        let pasta = pasta_trabalho.map(|p| texto_largo(&p.to_string_lossy()));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: pcwstr(&operacao),
            lpFile: pcwstr(&alvo),
            lpParameters: params
                .as_ref()
                .map_or(windows::core::PCWSTR::null(), |p| pcwstr(p)),
            lpDirectory: pasta
                .as_ref()
                .map_or(windows::core::PCWSTR::null(), |p| pcwstr(p)),
            nShow: if escondido { SW_HIDE.0 } else { SW_SHOWNORMAL.0 },
            ..Default::default()
        };
        // SAFETY: textos UTF-16 vivos durante a chamada; `info`
        // com cbSize do tamanho real; hProcess devolvido vai ao
        // guard e fecha uma vez.
        let abriu = unsafe { ShellExecuteExW(&mut info) }.is_ok();
        if !abriu {
            return (false, None);
        }
        if info.hProcess.is_invalid() {
            return (true, None);
        }
        let handle = crate::comum::HandleGuard(info.hProcess);
        // SAFETY: handle vivo no guard; GetProcessId so le o pid.
        let pid = unsafe { GetProcessId(handle.get()) };
        (true, (pid != 0).then_some(pid))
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

/// Relanca executavel com argumentos e, se `escondido`, pedindo
/// nascimento sem janela (SW_HIDE).
pub fn abrir_caminho_modo(
    caminho: &str,
    pasta_trabalho: Option<&Path>,
    argumentos: &str,
    escondido: bool,
) -> bool {
    #[cfg(windows)]
    {
        imp::abrir_caminho_modo(caminho, pasta_trabalho, argumentos, escondido)
    }
    #[cfg(not(windows))]
    {
        let _ = (caminho, pasta_trabalho, argumentos, escondido);
        false
    }
}

/// Igual a [`abrir_caminho_modo`], devolvendo o pid criado
/// quando o Windows o identifica: relancamento sem janela
/// esconde a janela desse pid (e dos descendentes dele), nao a
/// de copia nova aberta pela pessoa.
pub fn abrir_caminho_modo_com_pid(
    caminho: &str,
    pasta_trabalho: Option<&Path>,
    argumentos: &str,
    escondido: bool,
) -> (bool, Option<u32>) {
    #[cfg(windows)]
    {
        imp::abrir_caminho_modo_com_pid(caminho, pasta_trabalho, argumentos, escondido)
    }
    #[cfg(not(windows))]
    {
        let _ = (caminho, pasta_trabalho, argumentos, escondido);
        (false, None)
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
