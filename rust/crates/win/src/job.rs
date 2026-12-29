//! Teto de CPU via Job Object: `job_criar`, `job_definir_teto` e
//! `job_adicionar` do Python.
//!
//! Nao existe sair de um job: o mesmo job liga e desliga o teto
//! ([`JobCpu::definir_teto_percentual`] com `None`/`0`, ou
//! [`JobCpu::zerar`]). Fechar o handle do job (derrubar o [`JobCpu`]) nao
//! encerra os processos dele, porque o job nao e criado com
//! kill-on-close, igual ao Python.

/// Um Job Object com teto de CPU ajustavel. Dono do handle: derrubar o
/// valor fecha o handle, sem tocar nos processos que entraram nele.
pub struct JobCpu {
    #[cfg(windows)]
    handle: crate::comum::HandleGuard,
    #[cfg(not(windows))]
    _privado: (),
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
}

#[cfg(windows)]
mod imp {
    use windows::core::PCWSTR;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectCpuRateControlInformation,
        SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
        JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL_ENABLE,
        JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
    };
    use windows::Win32::System::Threading::{PROCESS_SET_QUOTA, PROCESS_TERMINATE};

    use super::JobCpu;
    use crate::comum::{abrir_processo, HandleGuard};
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

    pub(super) fn criar() -> Option<JobCpu> {
        // SAFETY: sem atributos de seguranca e sem nome, como no Python;
        // o handle devolvido passa a ser dono do guard.
        match unsafe { CreateJobObjectW(None, PCWSTR::null()) } {
            Ok(handle) if !handle.is_invalid() => Some(JobCpu {
                handle: HandleGuard(handle),
            }),
            _ => None,
        }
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
