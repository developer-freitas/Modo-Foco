//! Ajustes aplicados a processo e ao sistema durante o foco: afinidade,
//! prioridade de disco, prioridade do processo, barra de tarefas quieta
//! e plano de energia. Equivale a `afinidade_atual`/`definir_afinidade`,
//! `prioridade_disco_atual`/`definir_prioridade_disco`, `set_priority`,
//! `taskbar_quiet` e `power_scheme`/`set_power_scheme` do Python.

use crate::{LeituraBarraTarefas, PrioridadeProcesso, ValoresBarraTarefas};

/// Mascara de afinidade atual do processo (bit por processador logico),
/// ou `None` se nao der para ler.
pub fn afinidade_atual(pid: u32) -> Option<usize> {
    #[cfg(windows)]
    {
        imp::afinidade_atual(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Prende o processo aos processadores da mascara. Mascara 0 e recusada
/// sem chamar o Windows, igual ao Python. `false` em qualquer recusa.
pub fn definir_afinidade(pid: u32, mascara: usize) -> bool {
    #[cfg(windows)]
    {
        imp::definir_afinidade(pid, mascara)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, mascara);
        false
    }
}

/// `definir_afinidade` só se o pid ainda for o processo
/// esperado, conferindo no mesmo handle.
pub fn definir_afinidade_identidade(
    pid: u32,
    mascara: usize,
    lower: &str,
    caminho: &str,
    criado_em: Option<u64>,
) -> bool {
    #[cfg(windows)]
    {
        imp::definir_afinidade_identidade(pid, mascara, lower, caminho, criado_em)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, mascara, lower, caminho, criado_em);
        false
    }
}

/// Prioridade de disco atual (0 muito baixa, 1 baixa, 2 normal), lida
/// pela classe 33 do `NtQueryInformationProcess`. `None` se nao der para
/// ler; guarde o valor antes de baixar para restaurar depois.
pub fn prioridade_disco_atual(pid: u32) -> Option<i32> {
    #[cfg(windows)]
    {
        imp::prioridade_disco_atual(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Define a prioridade de disco (classe 33 do `NtSetInformationProcess`;
/// baixa = [`crate::PRIORIDADE_DISCO_BAIXA`]). Aceita 0..=4 para
/// restaurar o original lido (alta 3 / critica 4 inclusive); fora
/// disso e recusado sem chamar o Windows.
pub fn definir_prioridade_disco(pid: u32, valor: i32) -> bool {
    #[cfg(windows)]
    {
        imp::definir_prioridade_disco(pid, valor)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, valor);
        false
    }
}

/// `definir_prioridade_disco` só se o pid ainda for o processo
/// esperado, conferindo no mesmo handle.
pub fn definir_prioridade_disco_identidade(
    pid: u32,
    valor: i32,
    lower: &str,
    caminho: &str,
    criado_em: Option<u64>,
) -> bool {
    #[cfg(windows)]
    {
        imp::definir_prioridade_disco_identidade(pid, valor, lower, caminho, criado_em)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, valor, lower, caminho, criado_em);
        false
    }
}

/// Prioridade atual do processo; `None` se nao der para ler ou o valor
/// nao for um nivel conhecido.
pub fn prioridade_processo_atual(pid: u32) -> Option<PrioridadeProcesso> {
    #[cfg(windows)]
    {
        imp::prioridade_processo_atual(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Define a prioridade do processo (o `set_priority` do Python).
/// `false` em qualquer recusa.
pub fn definir_prioridade_processo(pid: u32, prioridade: PrioridadeProcesso) -> bool {
    #[cfg(windows)]
    {
        imp::definir_prioridade_processo(pid, prioridade)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, prioridade);
        false
    }
}

/// `definir_prioridade_processo` só se o pid ainda for o
/// processo esperado, conferindo no mesmo handle.
pub fn definir_prioridade_processo_identidade(
    pid: u32,
    prioridade: PrioridadeProcesso,
    lower: &str,
    caminho: &str,
    criado_em: Option<u64>,
) -> bool {
    #[cfg(windows)]
    {
        imp::definir_prioridade_processo_identidade(pid, prioridade, lower, caminho, criado_em)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, prioridade, lower, caminho, criado_em);
        false
    }
}

/// Barra de tarefas quieta: desliga a caixa de pesquisa e os Widgets
/// (eles chamam o Edge de volta durante o foco) e devolve os valores
/// antigos para [`restaurar_barra_tarefas`]. `None` se o registro nao
/// puder ser aberto/escrito; nesse caso nada foi guardado e quem chama
/// nao deve tentar restaurar.
/// Le os valores atuais sem mexer: `None` se a chave nao abre;
/// por valor, ausente e ilegive sao estados diferentes.
pub fn ler_barra_tarefas() -> Option<LeituraBarraTarefas> {
    #[cfg(windows)]
    {
        imp::ler_barra_tarefas()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn barra_tarefas_quieta() -> Option<ValoresBarraTarefas> {
    #[cfg(windows)]
    {
        imp::barra_tarefas_quieta()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Devolve pesquisa e Widgets exatamente como estavam: valor guardado
/// volta ao registro e valor que nao existia e apagado de novo.
/// `false` se o registro nao puder ser aberto/escrito.
///
/// `None` aqui e ambiguo (ausente ou ilegive na leitura antiga):
/// por seguranca, so apaga se o valor atual for exatamente o 0 que
/// a barra quieta escreveu; valor ilegive ou diferente nao se toca.
pub fn restaurar_barra_tarefas(valores: &ValoresBarraTarefas) -> bool {
    #[cfg(windows)]
    {
        imp::restaurar_barra_tarefas(valores)
    }
    #[cfg(not(windows))]
    {
        let _ = valores;
        false
    }
}

/// Restaura a partir da leitura com estado ([`ler_barra_tarefas`]):
/// ausente apaga o que a barra quieta escreveu, valor volta, e
/// ilegive nao se toca (nem apaga, nem sobrescreve). E o caminho
/// que carrega o estado da leitura ate a restauracao.
pub fn restaurar_barra_tarefas_estado(leitura: &LeituraBarraTarefas) -> bool {
    #[cfg(windows)]
    {
        imp::restaurar_barra_tarefas_estado(leitura)
    }
    #[cfg(not(windows))]
    {
        let _ = leitura;
        false
    }
}

/// GUID do plano de energia ativo, em texto minusculo como o `powercfg`
/// mostra e o Python guardava. `None` se nao der para ler.
///
/// O Python chamava `powercfg /getactivescheme`; aqui e a API direta
/// (`PowerGetActiveScheme`), sem processo filho nem texto para parsear.
pub fn plano_energia_atual() -> Option<String> {
    #[cfg(windows)]
    {
        imp::plano_energia_atual()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Ativa o plano de energia do GUID (ex.: [`crate::PLANO_ALTO_DESEMPENHO`]).
/// GUID malformado ou recusa do Windows vira `false`.
pub fn definir_plano_energia(guid: &str) -> bool {
    #[cfg(windows)]
    {
        imp::definir_plano_energia(guid)
    }
    #[cfg(not(windows))]
    {
        let _ = guid;
        false
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::GUID;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Power::{PowerGetActiveScheme, PowerSetActiveScheme};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Threading::{
        GetActiveProcessorCount, GetPriorityClass, GetProcessAffinityMask, SetPriorityClass,
        SetProcessAffinityMask, ALL_PROCESSOR_GROUPS, PROCESS_CREATION_FLAGS,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_NORMAL, WM_SETTINGCHANGE,
    };

    use crate::comum::{
        abrir_processo, abrir_processo_query, nt_consultar_fixo, nt_definir, pcwstr,
        texto_largo,
        CLASSE_PRIORIDADE_DISCO,
    };
    use crate::puro::{guid_de_texto, guid_para_texto};
    use crate::{EstadoValorBarra, LeituraBarraTarefas, PrioridadeProcesso, ValoresBarraTarefas};

    /// Acima de 64 processadores logicos a mascara de um `usize`
    /// so enxerga um grupo: ler/aplicar prenderia o processo no
    /// grupo errado. Sem afinidade nessa maquina, sem fingir.
    fn mascara_suportada() -> bool {
        // SAFETY: sem ponteiros; ALL_PROCESSOR_GROUPS soma os grupos.
        let logicos = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
        crate::puro::mascara_afinidade_suportada(logicos)
    }

    pub(super) fn afinidade_atual(pid: u32) -> Option<usize> {
        if !mascara_suportada() {
            return None;
        }
        let handle = abrir_processo_query(pid)?;
        let mut processo: usize = 0;
        let mut sistema: usize = 0;
        // SAFETY: as duas mascaras sao usize vivos; o Windows escreve a
        // mascara do processo e a do sistema neles em caso de sucesso.
        unsafe { GetProcessAffinityMask(handle.get(), &mut processo, &mut sistema) }.ok()?;
        if processo == 0 {
            None
        } else {
            Some(processo)
        }
    }

    pub(super) fn definir_afinidade(pid: u32, mascara: usize) -> bool {
        definir_afinidade_inner(pid, mascara, None)
    }

    pub(super) fn definir_afinidade_identidade(
        pid: u32,
        mascara: usize,
        lower: &str,
        caminho: &str,
        criado_em: Option<u64>,
    ) -> bool {
        definir_afinidade_inner(pid, mascara, Some((lower, caminho, criado_em)))
    }

    fn definir_afinidade_inner(
        pid: u32,
        mascara: usize,
        identidade: Option<(&str, &str, Option<u64>)>,
    ) -> bool {
        if mascara == 0 || !mascara_suportada() {
            return false;
        }
        let Some(handle) = abrir_processo(
            pid,
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        ) else {
            return false;
        };
        if let Some((lower, caminho, criado_em)) = identidade {
            if !crate::processos::imp::conferir_no_handle(
                handle.get(),
                lower,
                caminho,
                criado_em,
            ) {
                return false;
            }
        }
        // Mascara com processador fora da mascara do sistema:
        // recusar em vez de deixar o Windows prender torto.
        let (mut atual, mut sistema) = (0usize, 0usize);
        // SAFETY: mascaras vivas; handle de consulta do processo.
        if unsafe { GetProcessAffinityMask(handle.get(), &mut atual, &mut sistema) }.is_err()
            || sistema == 0
            || mascara & !sistema != 0
        {
            return false;
        }
        // SAFETY: o handle foi aberto com PROCESS_SET_INFORMATION para
        // esta chamada e a mascara nao e zero nem sai do sistema.
        unsafe { SetProcessAffinityMask(handle.get(), mascara) }.is_ok()
    }

    pub(super) fn prioridade_disco_atual(pid: u32) -> Option<i32> {
        let handle = abrir_processo_query(pid)?;
        let buffer = nt_consultar_fixo(handle.get(), CLASSE_PRIORIDADE_DISCO, 4)?;
        let bytes: [u8; 4] = buffer.get(..4)?.try_into().ok()?;
        Some(i32::from_le_bytes(bytes))
    }

    pub(super) fn definir_prioridade_disco(pid: u32, valor: i32) -> bool {
        definir_prioridade_disco_inner(pid, valor, None)
    }

    pub(super) fn definir_prioridade_disco_identidade(
        pid: u32,
        valor: i32,
        lower: &str,
        caminho: &str,
        criado_em: Option<u64>,
    ) -> bool {
        definir_prioridade_disco_inner(pid, valor, Some((lower, caminho, criado_em)))
    }

    fn definir_prioridade_disco_inner(
        pid: u32,
        valor: i32,
        identidade: Option<(&str, &str, Option<u64>)>,
    ) -> bool {
        if !crate::puro_ui::prioridade_disco_valida(valor) {
            return false;
        }
        let Some(handle) = abrir_processo(
            pid,
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        ) else {
            return false;
        };
        if let Some((lower, caminho, criado_em)) = identidade {
            if !crate::processos::imp::conferir_no_handle(
                handle.get(),
                lower,
                caminho,
                criado_em,
            ) {
                return false;
            }
        }
        nt_definir(
            handle.get(),
            CLASSE_PRIORIDADE_DISCO,
            &valor.to_le_bytes(),
        )
    }

    pub(super) fn prioridade_processo_atual(pid: u32) -> Option<PrioridadeProcesso> {
        let handle = abrir_processo_query(pid)?;
        // SAFETY: handle de consulta vivo; GetPriorityClass devolve 0 em
        // caso de erro, e 0 nao e nivel conhecido, entao vira None.
        let valor = unsafe { GetPriorityClass(handle.get()) };
        PrioridadeProcesso::de_valor(valor)
    }

    pub(super) fn definir_prioridade_processo(
        pid: u32,
        prioridade: PrioridadeProcesso,
    ) -> bool {
        definir_prioridade_processo_inner(pid, prioridade, None)
    }

    pub(super) fn definir_prioridade_processo_identidade(
        pid: u32,
        prioridade: PrioridadeProcesso,
        lower: &str,
        caminho: &str,
        criado_em: Option<u64>,
    ) -> bool {
        definir_prioridade_processo_inner(
            pid,
            prioridade,
            Some((lower, caminho, criado_em)),
        )
    }

    fn definir_prioridade_processo_inner(
        pid: u32,
        prioridade: PrioridadeProcesso,
        identidade: Option<(&str, &str, Option<u64>)>,
    ) -> bool {
        let Some(handle) = abrir_processo(
            pid,
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        ) else {
            return false;
        };
        if let Some((lower, caminho, criado_em)) = identidade {
            if !crate::processos::imp::conferir_no_handle(
                handle.get(),
                lower,
                caminho,
                criado_em,
            ) {
                return false;
            }
        }
        // SAFETY: o handle foi aberto com PROCESS_SET_INFORMATION para
        // esta chamada; o valor e uma classe de prioridade documentada.
        unsafe {
            SetPriorityClass(handle.get(), PROCESS_CREATION_FLAGS(prioridade.valor()))
        }
        .is_ok()
    }

    const CHAVE_BARRA: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    const VALOR_PESQUISA: &str = "SearchboxTaskbarMode";
    const VALOR_WIDGETS: &str = "TaskbarDa";

    /// Chave do registro aberta, fechando sozinha.
    struct ChaveGuard(HKEY);

    impl Drop for ChaveGuard {
        fn drop(&mut self) {
            // SAFETY: a chave veio de RegOpenKeyExW e este guard e o unico
            // dono; fechar uma vez, aqui, e o uso documentado.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    fn abrir_chave_barra() -> Option<ChaveGuard> {
        let caminho = texto_largo(CHAVE_BARRA);
        // Direitos minimos primeiro (ler e escrever valor): pedir
        // KEY_READ inteiro pode ser recusado por ACL/antivirus
        // mesmo com escrita liberada, e foi assim que restaurar
        // falhava com a barra ja certa. KEY_READ fica de reserva.
        for direitos in [KEY_QUERY_VALUE | KEY_SET_VALUE, KEY_READ | KEY_SET_VALUE] {
            let mut chave = HKEY::default();
            // SAFETY: `caminho` e UTF-16 com terminador vivo ate a
            // chamada terminar e `chave` e um HKEY vivo para
            // receber o resultado.
            let resultado = unsafe {
                RegOpenKeyExW(HKEY_CURRENT_USER, pcwstr(&caminho), None, direitos, &mut chave)
            };
            if resultado.is_ok() && !chave.is_invalid() {
                return Some(ChaveGuard(chave));
            }
        }
        None
    }

    fn ler_estado_dword(chave: HKEY, nome: &str) -> EstadoValorBarra {
        let nome_largo = texto_largo(nome);
        let mut tipo = REG_VALUE_TYPE::default();
        let mut dado = [0u8; 4];
        let mut tamanho = dado.len() as u32;
        // SAFETY: `nome_largo` vive ate a chamada terminar; `dado` tem 4
        // bytes e `tamanho` diz exatamente isso ao Windows.
        let resultado = unsafe {
            RegQueryValueExW(
                chave,
                pcwstr(&nome_largo),
                None,
                Some(&mut tipo),
                Some(dado.as_mut_ptr()),
                Some(&mut tamanho),
            )
        };
        if resultado.is_err() {
            // ERROR_FILE_NOT_FOUND (2) = valor ausente; qualquer
            // outro erro e ilegive, nao ausente.
            if resultado.0 == 2 {
                EstadoValorBarra::Ausente
            } else {
                EstadoValorBarra::Ilegivel
            }
        } else if tipo != REG_DWORD || tamanho != 4 {
            EstadoValorBarra::Ilegivel
        } else {
            EstadoValorBarra::Valor(u32::from_le_bytes(dado))
        }
    }

    pub(super) fn ler_barra_tarefas() -> Option<LeituraBarraTarefas> {
        let chave = abrir_chave_barra()?;
        Some(LeituraBarraTarefas {
            pesquisa: ler_estado_dword(chave.0, VALOR_PESQUISA),
            widgets: ler_estado_dword(chave.0, VALOR_WIDGETS),
        })
    }

    fn escrever_dword(chave: HKEY, nome: &str, valor: u32) -> bool {
        let nome_largo = texto_largo(nome);
        // SAFETY: `nome_largo` vive ate a chamada terminar e os 4 bytes do
        // valor sao passados como fatia, com o tamanho implicito nela.
        let resultado = unsafe {
            RegSetValueExW(
                chave,
                pcwstr(&nome_largo),
                None,
                REG_DWORD,
                Some(&valor.to_le_bytes()),
            )
        };
        resultado.is_ok()
    }

    fn apagar_valor(chave: HKEY, nome: &str) -> bool {
        let nome_largo = texto_largo(nome);
        // SAFETY: `nome_largo` vive ate a chamada terminar; apagar valor
        // que ja nao existe devolve erro, tratado como "ja estava como
        // devia" por quem chama.
        let resultado = unsafe { RegDeleteValueW(chave, pcwstr(&nome_largo)) };
        resultado.is_ok()
    }

    /// Avisa o Explorer que as configuracoes da barra mudaram, igual ao
    /// broadcast do Python.
    fn avisar_barra() {
        let aviso = texto_largo("TraySettings");
        // SAFETY: broadcast de WM_SETTINGCHANGE com o texto vivo ate a
        // chamada terminar; o timeout impede janela travada de segurar.
        let _ = unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(pcwstr(&aviso).0 as isize),
                SMTO_NORMAL,
                1000,
                None,
            )
        };
    }

    /// Executa a acao decidida e confere lendo de volta. Ja no
    /// estado nao escreve nada (escrever 0 sobre 0 recusado
    /// prendia a desativacao com a barra ja certa). Escrita ou
    /// apagamento recusado tenta uma segunda vez e so falha se
    /// o valor lido continuar diferente do desejado: recusa que
    /// mesmo assim deixou o valor certo nao e falha.
    fn executar_acao_barra(chave: HKEY, nome: &str, acao: crate::puro::AcaoBarra) -> bool {
        use crate::puro::AcaoBarra;
        let desejado = match acao {
            AcaoBarra::JaEsta | AcaoBarra::NaoTocar => return true,
            AcaoBarra::Escrever(v) => EstadoValorBarra::Valor(v),
            AcaoBarra::Apagar => EstadoValorBarra::Ausente,
        };
        for _ in 0..2 {
            let feito = match acao {
                AcaoBarra::Escrever(v) => escrever_dword(chave, nome, v),
                AcaoBarra::Apagar => apagar_valor(chave, nome),
                _ => unreachable!(),
            };
            if ler_estado_dword(chave, nome) == desejado {
                return true;
            }
            if !feito {
                // Recusa declarada e valor diferente: uma segunda
                // tentativa cobre recusa passageira; depois disso
                // quem chama declara, sem prender o foco.
                continue;
            }
        }
        ler_estado_dword(chave, nome) == desejado
    }

    pub(super) fn barra_tarefas_quieta() -> Option<ValoresBarraTarefas> {
        let chave = abrir_chave_barra()?;
        let leitura = LeituraBarraTarefas {
            pesquisa: ler_estado_dword(chave.0, VALOR_PESQUISA),
            widgets: ler_estado_dword(chave.0, VALOR_WIDGETS),
        };
        // Valor ilegive nao se sobrescreve: sem original legivel
        // nao ha restauracao honesta depois. Ja em 0 nao escreve
        // nada. Ausente e valor legivel escrevem 0 conferido; o
        // retorno guarda o valor (None = ausente ou ilegive, e a
        // restauracao antiga so apaga o 0 que daqui saiu, nunca
        // o ilegive).
        let quietar = |estado: EstadoValorBarra, nome: &str| match estado {
            EstadoValorBarra::Ilegivel => false,
            atual => executar_acao_barra(
                chave.0,
                nome,
                crate::puro::acao_barra(atual, EstadoValorBarra::Valor(0)),
            ),
        };
        let pesquisa_ok = quietar(leitura.pesquisa, VALOR_PESQUISA);
        let widgets_ok = quietar(leitura.widgets, VALOR_WIDGETS);
        if !pesquisa_ok && !widgets_ok {
            return None;
        }
        avisar_barra();
        Some(ValoresBarraTarefas {
            pesquisa: match leitura.pesquisa {
                EstadoValorBarra::Valor(v) => Some(v),
                _ => None,
            },
            widgets: match leitura.widgets {
                EstadoValorBarra::Valor(v) => Some(v),
                _ => None,
            },
        })
    }

    fn restaurar_um(chave: HKEY, nome: &str, estado: EstadoValorBarra) -> bool {
        let atual = ler_estado_dword(chave, nome);
        executar_acao_barra(chave, nome, crate::puro::acao_barra(atual, estado))
    }

    pub(super) fn restaurar_barra_tarefas_estado(leitura: &LeituraBarraTarefas) -> bool {
        let Some(chave) = abrir_chave_barra() else {
            return false;
        };
        let pesquisa_ok = restaurar_um(chave.0, VALOR_PESQUISA, leitura.pesquisa);
        let widgets_ok = restaurar_um(chave.0, VALOR_WIDGETS, leitura.widgets);
        avisar_barra();
        pesquisa_ok && widgets_ok
    }

    pub(super) fn restaurar_barra_tarefas(valores: &ValoresBarraTarefas) -> bool {
        let Some(chave) = abrir_chave_barra() else {
            return false;
        };
        // API antiga: None mistura ausente com ilegive. So apaga
        // se o atual for o 0 da barra quieta; ilegive ou outro
        // valor fica intocado (antes o ilegive era apagado aqui).
        // Ja igual nao escreve, igual ao caminho novo.
        let um = |valor: Option<u32>, nome: &str| {
            let atual = ler_estado_dword(chave.0, nome);
            executar_acao_barra(chave.0, nome, crate::puro::acao_barra_antigo(atual, valor))
        };
        let pesquisa_ok = um(valores.pesquisa, VALOR_PESQUISA);
        let widgets_ok = um(valores.widgets, VALOR_WIDGETS);
        avisar_barra();
        pesquisa_ok && widgets_ok
    }

    pub(super) fn plano_energia_atual() -> Option<String> {
        let mut guid: *mut GUID = std::ptr::null_mut();
        // SAFETY: `guid` e um ponteiro vivo na pilha; em caso de sucesso o
        // Windows aloca o GUID e escreve o endereco nele, e a liberacao
        // com LocalFree abaixo e a documentada para essa alocacao.
        let resultado = unsafe { PowerGetActiveScheme(None, &mut guid) };
        if resultado.is_err() || guid.is_null() {
            return None;
        }
        // SAFETY: o ponteiro veio da chamada acima e aponta para um GUID
        // valido ate o LocalFree; a leitura copia os 16 bytes.
        let bytes = unsafe { std::ptr::read(guid.cast::<[u8; 16]>()) };
        // SAFETY: mesma alocacao da chamada acima, liberada uma unica vez
        // depois da copia.
        let _ = unsafe {
            windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(
                guid.cast(),
            )))
        };
        Some(guid_para_texto(&bytes))
    }

    pub(super) fn definir_plano_energia(guid_texto: &str) -> bool {
        let Some(bytes) = guid_de_texto(guid_texto) else {
            return false;
        };
        // GUID e repr(C) com os mesmos 16 bytes; montar pelos campos
        // evita reinterpretar a memoria.
        let guid = GUID {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        };
        // SAFETY: `guid` e um GUID vivo na pilha durante a chamada; plano
        // inexistente vira erro do Windows, nao comportamento indefinido.
        let resultado = unsafe { PowerSetActiveScheme(None, Some(&guid)) };
        resultado.is_ok()
    }

}
