//! Pecas compartilhadas da implementacao Windows: handle com fechamento
//! automatico, texto largo (UTF-16) e as duas chamadas do ntdll que a
//! crate `windows` nao expoe por completo.

use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Handle do Win32 que fecha sozinho ao sair de escopo. E o
/// `_fechar_handle` do Python sem depender de `finally` em cada funcao.
pub(crate) struct HandleGuard(pub(crate) HANDLE);

impl HandleGuard {
    pub(crate) fn get(&self) -> HANDLE {
        self.0
    }
}

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: o handle veio de uma chamada de abertura/criacao do
            // Win32 e este guard e o unico dono; fechar uma vez, aqui, e o
            // uso documentado. Erro ao fechar nao tem conserto possivel.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

/// Abre o processo com os direitos pedidos. `None` se o Windows recusar
/// (processo protegido, elevado ou que ja fechou).
pub(crate) fn abrir_processo(pid: u32, direitos: PROCESS_ACCESS_RIGHTS) -> Option<HandleGuard> {
    // SAFETY: OpenProcess so recebe valores (direitos, heranca, pid); o
    // handle devolvido, se houver, passa a ser dono do guard.
    match unsafe { OpenProcess(direitos, false, pid) } {
        Ok(handle) if !handle.is_invalid() => Some(HandleGuard(handle)),
        _ => None,
    }
}

/// Handle de consulta, igual ao `_open_process_query` do Python:
/// QUERY_INFORMATION e o direito documentado para token/tempos; LIMITED e
/// o reserva para processo protegido ou elevado, que recusa o primeiro.
pub(crate) fn abrir_processo_query(pid: u32) -> Option<HandleGuard> {
    abrir_processo(
        pid,
        PROCESS_QUERY_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
    )
    .or_else(|| abrir_processo(pid, PROCESS_QUERY_LIMITED_INFORMATION))
}

/// Texto Rust para UTF-16 com terminador nulo, pronto para `PCWSTR`.
pub(crate) fn texto_largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `PCWSTR` apontando para um buffer largo vivo. Quem chama garante que o
/// buffer vive ate a chamada do Win32 terminar.
pub(crate) fn pcwstr(buffer: &[u16]) -> PCWSTR {
    PCWSTR(buffer.as_ptr())
}

/// UTF-16 ate o primeiro nulo (ou ate o fim do buffer) para `String`.
/// Sequencia invalida vira caractere de substituicao, nunca panic.
pub(crate) fn texto_de_largo(buffer: &[u16]) -> String {
    let fim = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..fim])
}

// NtQueryInformationProcess existe na crate `windows` (modulo Wdk), mas
// NtSetInformationProcess nao; declarar os dois aqui mantem as classes
// 60 (linha de comando) e 33 (prioridade de disco) no mesmo lugar, como
// no mapa de DLLs do Python. NTSTATUS 0 = sucesso.
#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(
        process_handle: HANDLE,
        process_information_class: i32,
        process_information: *mut c_void,
        process_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
    fn NtSetInformationProcess(
        process_handle: HANDLE,
        process_information_class: i32,
        process_information: *const c_void,
        process_information_length: u32,
    ) -> i32;
}

/// Classe 60: `ProcessCommandLineInformation`.
pub(crate) const CLASSE_LINHA_COMANDO: i32 = 60;
/// Classe 33: `ProcessIoPriority` (prioridade de disco).
pub(crate) const CLASSE_PRIORIDADE_DISCO: i32 = 33;

/// Consulta informacao do processo via ntdll. Devolve o buffer preenchido
/// e o tamanho que o Windows reportou; `None` em qualquer recusa.
///
/// Primeiro pergunta o tamanho (buffer nulo), depois le de verdade, igual
/// ao Python. Se o tamanho crescer entre as duas chamadas, tenta de novo
/// uma vez com o tamanho novo.
pub(crate) fn nt_consultar(handle: HANDLE, classe: i32) -> Option<Vec<u8>> {
    let mut tamanho: u32 = 0;
    // SAFETY: buffer nulo com tamanho 0 e a forma documentada de perguntar
    // o tamanho necessario; `tamanho` e um u32 vivo na pilha.
    unsafe {
        NtQueryInformationProcess(
            handle,
            classe,
            std::ptr::null_mut(),
            0,
            &mut tamanho,
        );
    }
    if tamanho == 0 {
        return None;
    }
    for _ in 0..2 {
        let mut buffer = vec![0u8; tamanho as usize];
        let mut retornado: u32 = 0;
        // SAFETY: `buffer` tem `tamanho` bytes e vive ate a chamada
        // terminar; o Windows escreve no maximo esse tanto e reporta
        // quantos bytes a informacao ocupa em `retornado`.
        let status = unsafe {
            NtQueryInformationProcess(
                handle,
                classe,
                buffer.as_mut_ptr().cast(),
                tamanho,
                &mut retornado,
            )
        };
        if status == 0 {
            let usados = (retornado as usize).min(buffer.len());
            buffer.truncate(usados);
            return Some(buffer);
        }
        if retornado > tamanho {
            tamanho = retornado;
            continue;
        }
        return None;
    }
    None
}

/// Consulta de tamanho fixo conhecido, direto no buffer final, igual ao
/// Python (`prioridade_disco_atual` consulta a classe 33 com um `c_int`
/// de 4 bytes). Perguntar o tamanho com buffer nulo antes nao serve
/// para classe de tamanho fixo: o Windows pode nao reportar tamanho
/// nenhum nessa pergunta e a leitura viraria `None` para sempre, o que
/// fazia o fundo nunca baixar a prioridade de disco (original
/// ilegivel = nao mexe). `None` em qualquer recusa.
pub(crate) fn nt_consultar_fixo(handle: HANDLE, classe: i32, tamanho: usize) -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; tamanho];
    let mut retornado: u32 = 0;
    // SAFETY: `buffer` tem `tamanho` bytes e vive ate a chamada
    // terminar; o Windows escreve no maximo esse tanto.
    let status = unsafe {
        NtQueryInformationProcess(
            handle,
            classe,
            buffer.as_mut_ptr().cast(),
            tamanho as u32,
            &mut retornado,
        )
    };
    if status != 0 {
        return None;
    }
    let usados = (retornado as usize).min(buffer.len());
    if usados == 0 {
        // Classe de tamanho fixo aceita sem reportar retorno: o buffer
        // inteiro e o dado, como no Python, que le o c_int direto.
        Some(buffer)
    } else {
        buffer.truncate(usados);
        Some(buffer)
    }
}

/// Define informacao do processo via ntdll. `true` so com NTSTATUS 0.
pub(crate) fn nt_definir(handle: HANDLE, classe: i32, dado: &[u8]) -> bool {
    // SAFETY: `dado` vive ate a chamada terminar e o tamanho passado e o
    // tamanho real da fatia; quem chama monta o dado no formato da classe.
    let status = unsafe {
        NtSetInformationProcess(
            handle,
            classe,
            dado.as_ptr().cast(),
            dado.len() as u32,
        )
    };
    status == 0
}
