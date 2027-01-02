//! Teto de CPU via Job Object: `job_criar`, `job_definir_teto` e
//! `job_adicionar` do Python.
//!
//! Nao existe sair de um job: o mesmo job liga e desliga o teto
//! ([`JobCpu::definir_teto_percentual`] com `None`/`0`, ou
//! [`JobCpu::zerar`]). Fechar o handle do job (derrubar o [`JobCpu`]) nao
//! encerra os processos dele, porque o job nao e criado com
//! kill-on-close de proposito: matar o Modo Foco nao pode matar os
//! aplicativos limitados junto. O preco: se o Modo Foco morrer sem
//! restaurar, o teto fica nos processos. Por isso o job nasce com
//! nome unico ([`JobCpu::nome`]): um processo vigia abre o job pelo
//! nome ([`limpar_teto_orfao`]) e desliga o teto quando o dono some.

/// Um Job Object com teto de CPU ajustavel. Dono do handle: derrubar o
/// valor fecha o handle, sem tocar nos processos que entraram nele.
pub struct JobCpu {
    #[cfg(windows)]
    handle: crate::comum::HandleGuard,
    nome: String,
    #[cfg(not(windows))]
    _privado: (),
}

/// Desliga o teto de um job orfao pelo nome (o vigia chama isto
/// quando o processo dono do job morreu). `false` se o job nao
/// existir mais ou o Windows recusar.
pub fn limpar_teto_orfao(nome: &str) -> bool {
    #[cfg(windows)]
    {
        imp::limpar_teto_orfao(nome)
    }
    #[cfg(not(windows))]
    {
        let _ = nome;
        false
    }
}

/// Espera o processo `pid` terminar (vigia do teto órfão).
/// `true` se terminou ou já não existe; `false` se o Windows
/// recusar abrir (aí o vigia desiste sem tocar no teto).
///
/// Sem a hora de criação, pid já reusado antes de o vigia abrir
/// faz o vigia esperar o processo errado: prefira
/// [`esperar_processo_criado`].
pub fn esperar_processo(pid: u32) -> bool {
    #[cfg(windows)]
    {
        imp::esperar_processo(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Igual a [`esperar_processo`], conferindo a hora de criação:
/// pid reusado por outro processo conta como "o dono já morreu"
/// (não espera o estranho para sempre).
pub fn esperar_processo_criado(pid: u32, criado_em: Option<u64>) -> bool {
    #[cfg(windows)]
    {
        imp::esperar_processo_criado(pid, criado_em)
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, criado_em);
        false
    }
}

impl JobCpu {
    /// Cria o job. `None` se o Windows recusar (no Python, isso vira o
    /// motivo visivel "Windows recusou criar o controle", nao erro do
    /// ciclo).
    pub fn criar() -> Option<Self> {
        #[cfg(windows)]
        {
            imp::criar()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// Nome unico do job nesta sessao, para o vigia abrir e
    /// desligar o teto se o Modo Foco morrer sem restaurar.
    pub fn nome(&self) -> &str {
        &self.nome
    }

    /// Define o teto em percentual de todo o processador (12,5 = um
    /// nucleo fisico em oito). `None` ou `0` desliga o teto mantendo os
    /// processos no job. Valor acima de 100 e preso em 100.
    /// `false` se o Windows recusar.
    pub fn definir_teto_percentual(&self, percent: Option<f64>) -> bool {
        #[cfg(windows)]
        {
            imp::definir_teto(self, percent)
        }
        #[cfg(not(windows))]
        {
            let _ = percent;
            false
        }
    }

    /// Desliga o teto (o processo continua no job, sem limite).
    pub fn zerar(&self) -> bool {
        self.definir_teto_percentual(None)
    }

    /// Coloca o processo no job, sob o teto atual. `false` se nao der
    /// para abrir o processo ou o Windows recusar a entrada (por exemplo,
    /// processo que ja esta em outro job incompativel).
    pub fn adicionar(&self, pid: u32) -> bool {
        #[cfg(windows)]
        {
            imp::adicionar(self, pid)
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
            false
        }
    }

    /// `adicionar` só se o pid ainda for o processo esperado,
    /// conferindo no mesmo handle que entra no job.
    pub fn adicionar_identidade(
        &self,
        pid: u32,
        lower: &str,
        caminho: &str,
        criado_em: Option<u64>,
    ) -> bool {
        #[cfg(windows)]
        {
            imp::adicionar_identidade(self, pid, lower, caminho, criado_em)
        }
        #[cfg(not(windows))]
        {
            let _ = (pid, lower, caminho, criado_em);
            false
        }
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
        OpenJobObjectW, SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
        JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
        JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    };
    use windows::Win32::System::SystemServices::JOB_OBJECT_SET_ATTRIBUTES;
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    use super::JobCpu;
    use crate::comum::{abrir_processo, pcwstr, texto_largo, HandleGuard};
    use crate::puro::cpu_rate_value;

    // O handle do job e dono unico e as chamadas de informacao/atribuicao
    // do Win32 sao seguras entre threads; o limitador pode guardar o job
    // numa thread e ajustar o teto de outra.
    // SAFETY: ver o comentario acima; nenhum acesso ao handle acontece
    // fora das chamadas documentadas, e o fechamento so ocorre no Drop,
    // quando nao resta referencia.
    unsafe impl Send for JobCpu {}
    // SAFETY: idem; `definir_teto_percentual` e `adicionar` so chamam
    // APIs do Win32 seguras para uso concorrente sobre o mesmo job.
    unsafe impl Sync for JobCpu {}

    /// Aleatorio da encarnacao: relogio de alta resolucao + pid +
    /// endereco, misturados. Nao e segredo, e unicidade.
    fn aleatorio_encarnacao() -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
            .hash(&mut hasher);
        // SAFETY: sem ponteiros; pid deste processo.
        unsafe { GetCurrentProcessId() }.hash(&mut hasher);
        (&hasher as *const _ as usize).hash(&mut hasher);
        hasher.finish()
    }

    pub(super) fn criar() -> Option<JobCpu> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQUENCIA: AtomicU64 = AtomicU64::new(0);
        // Nome unico por encarnacao (pid+sequencia+aleatorio):
        // pid reusado nao reabre job velho com membros. Se mesmo
        // assim o nome ja existir (ERROR_ALREADY_EXISTS), tenta
        // outro em vez de adotar o job alheio.
        for _ in 0..8 {
            let nome = crate::puro_ui::nome_job_cpu_unico(
                // SAFETY: sem ponteiros; pid deste processo.
                unsafe { GetCurrentProcessId() },
                SEQUENCIA.fetch_add(1, Ordering::Relaxed),
                aleatorio_encarnacao(),
            );
            let nome_largo = texto_largo(&nome);
            // SAFETY: sem atributos de seguranca, nome vivo na
            // chamada; handle devolvido vai ao guard.
            let criado = unsafe { CreateJobObjectW(None, pcwstr(&nome_largo)) };
            // SAFETY: GetLastError logo apos a criacao diz se o
            // nome ja existia.
            let ja_existia =
                unsafe { windows::Win32::Foundation::GetLastError() }
                    == windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
            match criado {
                Ok(handle) if !handle.is_invalid() && !ja_existia => {
                    return Some(JobCpu {
                        handle: HandleGuard(handle),
                        nome,
                    });
                }
                Ok(handle) if !handle.is_invalid() => {
                    drop(HandleGuard(handle));
                    continue;
                }
                _ => return None,
            }
        }
        None
    }

    pub(super) fn esperar_processo(pid: u32) -> bool {
        esperar_processo_criado(pid, None)
    }

    pub(super) fn esperar_processo_criado(pid: u32, criado_em: Option<u64>) -> bool {
        if pid == 0 {
            return true;
        }
        let Some(handle) = abrir_processo(
            pid,
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
        ) else {
            // Ja fechou (ou sem acesso): so confirma morte se
            // tambem nao abre para consulta.
            return abrir_processo(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_none();
        };
        // Identidade: pid reusado (outra hora de criacao) = dono
        // ja morreu; nao espera o estranho.
        if let Some(esperado) = criado_em {
            let (_, criado_atual) = crate::processos::imp::tempos_de_handle(handle.get());
            if criado_atual != Some(esperado) {
                return true;
            }
        }
        // Espera em fatias conferindo o retorno: WAIT_OBJECT_0 =
        // terminou; WAIT_TIMEOUT = confere de novo; erro = desiste
        // sem tocar no teto. O handle aberto prende o objeto do
        // processo, entao reuso de pid nao troca quem se espera.
        loop {
            // SAFETY: handle valido do guard, espera documentada.
            let retorno = unsafe { WaitForSingleObject(handle.get(), 60_000) };
            match retorno {
                windows::Win32::Foundation::WAIT_OBJECT_0 => return true,
                windows::Win32::Foundation::WAIT_TIMEOUT => {
                    let mut codigo: u32 = 0;
                    // SAFETY: codigo vivo; handle de consulta.
                    let ok = unsafe {
                        windows::Win32::System::Threading::GetExitCodeProcess(
                            handle.get(),
                            &mut codigo,
                        )
                    };
                    if ok.is_ok() && codigo != 259 {
                        return true;
                    }
                    if ok.is_err() {
                        return false;
                    }
                }
                _ => return false,
            }
        }
    }

    pub(super) fn limpar_teto_orfao(nome: &str) -> bool {
        if nome.is_empty() {
            return false;
        }
        let nome_largo = texto_largo(nome);
        // SAFETY: nome vivo na chamada; handle devolvido vai ao guard.
        let Ok(handle) =
            (unsafe { OpenJobObjectW(JOB_OBJECT_SET_ATTRIBUTES, false, pcwstr(&nome_largo)) })
        else {
            return false;
        };
        if handle.is_invalid() {
            return false;
        }
        let job = JobCpu {
            handle: HandleGuard(handle),
            nome: nome.to_string(),
        };
        definir_teto(&job, None)
    }

    pub(super) fn definir_teto(job: &JobCpu, percent: Option<f64>) -> bool {
        let mut info = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
        if let Some(percent) = percent.filter(|p| *p > 0.0) {
            info.ControlFlags =
                JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
            info.Anonymous = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                CpuRate: cpu_rate_value(percent),
            };
        }
        // Com percent None/0, ControlFlags zerado desliga o teto.
        // SAFETY: `info` e a estrutura viva do tamanho exato que a classe
        // JobObjectCpuRateControlInformation espera; o tamanho passado e
        // o tamanho real dela.
        unsafe {
            SetInformationJobObject(
                job.handle.get(),
                JobObjectCpuRateControlInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            )
        }
        .is_ok()
    }

    pub(super) fn adicionar_identidade(
        job: &JobCpu,
        pid: u32,
        lower: &str,
        caminho: &str,
        criado_em: Option<u64>,
    ) -> bool {
        let Some(processo) = abrir_processo(
            pid,
            PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
        ) else {
            return false;
        };
        if !crate::processos::imp::conferir_no_handle(
            processo.get(),
            lower,
            caminho,
            criado_em,
        ) {
            return false;
        }
        // SAFETY: handles vivos nos guards; identidade conferida
        // no mesmo handle que entra no job.
        unsafe { AssignProcessToJobObject(job.handle.get(), processo.get()) }.is_ok()
    }

    pub(super) fn adicionar(job: &JobCpu, pid: u32) -> bool {
        // Mesmos direitos do Python: SET_QUOTA para entrar no job,
        // TERMINATE junto.
        let Some(processo) = abrir_processo(pid, PROCESS_SET_QUOTA | PROCESS_TERMINATE) else {
            return false;
        };
        // SAFETY: os dois handles estao vivos nos guards durante a
        // chamada; o processo foi aberto com o direito que a atribuicao
        // pede.
        unsafe { AssignProcessToJobObject(job.handle.get(), processo.get()) }.is_ok()
    }
}
