//! Icone nos icones ocultos (bandeja) e atalho global Ctrl+Alt+F.
//! Equivale a `TrayIcon` e `_hotkey_worker` do Python: cada um roda numa
//! thread propria com janela escondida e avisa a interface por canal, sem
//! tocar na interface de fora.

use std::path::Path;
use std::sync::mpsc::Receiver;

/// O que a bandeja/atalho pede para a interface fazer. Sao as strings
/// `"open"`, `"config"`, `"toggle"` e `"exit"` da fila do Python.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventoBandeja {
    /// Duplo clique no icone ou "Abrir o Modo Foco" no menu.
    Abrir,
    /// "Configuracoes" no menu.
    Configuracoes,
    /// "Ativar/Desativar foco" no menu ou Ctrl+Alt+F.
    AlternarFoco,
    /// "Sair do Modo Foco" no menu.
    Sair,
}

/// Icone na bandeja. Derrubar o valor remove o icone e encerra a thread
/// dele. So faz sentido um por processo, como no Python.
pub struct Bandeja {
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(windows)]
    cancelar: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
    #[cfg(not(windows))]
    _privado: (),
}

impl Bandeja {
    /// Cria o icone (duplo clique abre, botao direito tem o menu) e
    /// devolve o canal de eventos. `caminho_icone` e o `.ico` do Modo
    /// Foco; sem ele, ou se o Windows recusar o arquivo, entra o icone
    /// padrao do sistema, igual ao Python. `foco_ativo` e o estado
    /// inicial do rotulo "Ativar/Desativar foco" do menu.
    ///
    /// `None` se a janela escondida nao puder ser criada (ou fora do
    /// Windows).
    pub fn criar(
        caminho_icone: Option<&Path>,
        foco_ativo: bool,
    ) -> Option<(Self, Receiver<EventoBandeja>)> {
        #[cfg(windows)]
        {
            imp::criar_bandeja(caminho_icone, foco_ativo)
        }
        #[cfg(not(windows))]
        {
            let _ = (caminho_icone, foco_ativo);
            None
        }
    }

    /// Atualiza o rotulo do menu ("Ativar foco" / "Desativar foco").
    pub fn definir_foco_ativo(&self, ativo: bool) {
        #[cfg(windows)]
        {
            imp::definir_foco_ativo(ativo);
        }
        #[cfg(not(windows))]
        {
            let _ = ativo;
        }
    }
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            imp::remover_bandeja(self.hwnd, &self.cancelar, self.thread.take());
        }
    }
}

/// Atalho global Ctrl+Alt+F, que alterna o foco de qualquer lugar sem
/// abrir a janela. Derrubar o valor desregistra o atalho e encerra a
/// thread dele.
pub struct AtalhoGlobal {
    #[cfg(windows)]
    thread_id: u32,
    #[cfg(windows)]
    cancelar: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
    #[cfg(not(windows))]
    _privado: (),
}

impl AtalhoGlobal {
    /// Registra o Ctrl+Alt+F e devolve o canal que recebe
    /// [`EventoBandeja::AlternarFoco`] a cada aperto. `None` se o atalho
    /// ja estiver tomado por outro programa (o Python tambem desiste em
    /// silencio nesse caso) ou fora do Windows.
    pub fn criar() -> Option<(Self, Receiver<EventoBandeja>)> {
        #[cfg(windows)]
        {
            imp::criar_atalho()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

impl Drop for AtalhoGlobal {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            imp::remover_atalho(self.thread_id, &self.cancelar, self.thread.take());
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
    use std::sync::{Arc, Mutex};

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, IsWindow, LoadIconW,
        LoadImageW, PostMessageW, PostQuitMessage, PostThreadMessageW, RegisterClassW,
        RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, TranslateMessage, HICON,
        IDI_APPLICATION, IMAGE_ICON, LR_LOADFROMFILE, MF_SEPARATOR, MF_STRING, MSG,
        TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY,
        WM_HOTKEY, WM_LBUTTONDBLCLK, WM_NULL, WM_QUIT, WM_RBUTTONUP, WNDCLASSW,
    };

    use super::{AtalhoGlobal, Bandeja, EventoBandeja};
    use crate::comum::{pcwstr, texto_largo};

    const TRAY_CALLBACK: u32 = WM_APP + 1;
    const MENU_ABRIR: usize = 1001;
    const MENU_SAIR: usize = 1002;
    const MENU_CONFIG: usize = 1003;
    const MENU_ALTERNAR: usize = 1004;
    const ID_ICONE: u32 = 1;

    static REMETENTE: Mutex<Option<Sender<EventoBandeja>>> = Mutex::new(None);
    static FOCO_ATIVO: AtomicBool = AtomicBool::new(false);
    static TASKBAR_CREATED: std::sync::atomic::AtomicU32 =
        std::sync::atomic::AtomicU32::new(0);
    /// Icone que entrou de verdade na bandeja + se e nosso
    /// (carregado do arquivo, destruir ao sair) ou do sistema.
    static ICONE_BANDEJA: Mutex<Option<(isize, bool)>> = Mutex::new(None);
    static JANELA_BANDEJA: AtomicIsize = AtomicIsize::new(0);

    fn dica_estado() -> &'static str {
        if FOCO_ATIVO.load(Ordering::Relaxed) {
            "Modo Foco — foco ativo"
        } else {
            "Modo Foco — foco desativado"
        }
    }

    fn enviar(evento: EventoBandeja) {
        if let Ok(guard) = REMETENTE.lock() {
            if let Some(remetente) = guard.as_ref() {
                let _ = remetente.send(evento);
            }
        }
    }

    fn icone_guardado() -> HICON {
        ICONE_BANDEJA
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|(h, _)| HICON(h as *mut std::ffi::c_void))
            .unwrap_or_else(icone_padrao)
    }

    pub(super) fn definir_foco_ativo(ativo: bool) {
        FOCO_ATIVO.store(ativo, Ordering::Relaxed);
        let janela = JANELA_BANDEJA.load(Ordering::Relaxed);
        if janela == 0 {
            return;
        }
        let hwnd = HWND(janela as *mut std::ffi::c_void);
        // HWND morto nao recebe NIM_MODIFY: limpa o estatico.
        // SAFETY: consulta de leitura.
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            let _ = JANELA_BANDEJA.compare_exchange(janela, 0, Ordering::Relaxed, Ordering::Relaxed);
            return;
        }
        let dados = dados_icone(hwnd, icone_guardado());
        // SAFETY: `dados` identifica o icone vivo com a dica nova.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &dados) };
    }

    /// Espera a thread terminar fora do caminho de quem chamou
    /// (timeout/drop nao travam, mas a thread nao fica orfa sem
    /// dono: alguem sempre da join nela).
    fn recolher(thread: std::thread::JoinHandle<()>) {
        let _ = std::thread::Builder::new()
            .name("modo-foco-recolhe".to_string())
            .spawn(move || {
                let _ = thread.join();
            });
    }

    pub(super) fn criar_bandeja(
        caminho_icone: Option<&Path>,
        foco_ativo: bool,
    ) -> Option<(Bandeja, Receiver<EventoBandeja>)> {
        definir_foco_ativo(foco_ativo);
        let (remetente, receptor) = channel::<EventoBandeja>();
        match REMETENTE.lock() {
            Ok(mut guard) => *guard = Some(remetente),
            Err(_) => return None,
        }
        let caminho: Option<PathBuf> = caminho_icone.map(Path::to_path_buf);
        let cancelar = Arc::new(AtomicBool::new(false));
        let cancelar_thread = cancelar.clone();
        let (aviso_pronto, espera_pronto) = sync_channel::<isize>(1);
        let thread = std::thread::Builder::new()
            .name("modo-foco-bandeja".to_string())
            .spawn(move || rodar_bandeja(caminho, aviso_pronto, cancelar_thread));
        let thread = match thread {
            Ok(thread) => thread,
            Err(_) => {
                limpar_remetente();
                return None;
            }
        };
        match espera_pronto.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(hwnd) if hwnd != 0 => Some((
                Bandeja {
                    hwnd,
                    cancelar,
                    thread: Some(thread),
                },
                receptor,
            )),
            _ => {
                // Timeout/falha: cancela, fecha a janela se ja
                // existir e recolhe a thread. Nada de icone orfao
                // nascendo depois sem dono.
                cancelar.store(true, Ordering::Relaxed);
                let janela = JANELA_BANDEJA.load(Ordering::Relaxed);
                if janela != 0 {
                    // SAFETY: post para a janela da bandeja; se ja
                    // morreu, apenas falha.
                    let _ = unsafe {
                        PostMessageW(
                            Some(HWND(janela as *mut std::ffi::c_void)),
                            WM_CLOSE,
                            WPARAM(0),
                            LPARAM(0),
                        )
                    };
                }
                limpar_remetente();
                recolher(thread);
                None
            }
        }
    }

    fn limpar_remetente() {
        if let Ok(mut guard) = REMETENTE.lock() {
            *guard = None;
        }
    }

    fn rodar_bandeja(
        caminho_icone: Option<PathBuf>,
        aviso_pronto: SyncSender<isize>,
        cancelar: Arc<AtomicBool>,
    ) {
        // SAFETY: nome nulo devolve o modulo do proprio executavel.
        let instancia = match unsafe { GetModuleHandleW(PCWSTR::null()) } {
            Ok(modulo) => HINSTANCE(modulo.0),
            Err(_) => {
                let _ = aviso_pronto.send(0);
                return;
            }
        };
        let classe = texto_largo("ModoFocoTray");
        let titulo = texto_largo("Modo Foco");
        let definicao = WNDCLASSW {
            lpfnWndProc: Some(procedimento_janela),
            hInstance: instancia,
            lpszClassName: pcwstr(&classe),
            ..Default::default()
        };
        // SAFETY: definicao e nome vivos na chamada; classe ja
        // registrada devolve 0 e a criacao decide.
        let _ = unsafe { RegisterClassW(&definicao) };
        // SAFETY: classe e titulo vivos; janela escondida zero.
        let janela = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                pcwstr(&classe),
                pcwstr(&titulo),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instancia),
                None,
            )
        };
        let hwnd = match janela {
            Ok(hwnd) if !hwnd.is_invalid() => hwnd,
            _ => {
                let _ = aviso_pronto.send(0);
                return;
            }
        };
        JANELA_BANDEJA.store(hwnd.0 as isize, Ordering::Relaxed);
        if cancelar.load(Ordering::Relaxed) {
            // Criador desistiu (timeout) antes do icone: nada nasce.
            let _ = aviso_pronto.send(0);
            // SAFETY: janela desta thread; WM_DESTROY limpa estaticos.
            let _ = unsafe { DestroyWindow(hwnd) };
            laco_mensagens();
            return;
        }
        let nome_taskbar = texto_largo("TaskbarCreated");
        // SAFETY: nome vivo durante a chamada.
        let taskbar_created = unsafe { RegisterWindowMessageW(pcwstr(&nome_taskbar)) };
        TASKBAR_CREATED.store(taskbar_created, Ordering::Relaxed);
        let (icone, proprio) = carregar_icone(caminho_icone.as_deref());
        let adicionado = adicionar_icone(hwnd, icone);
        match adicionado {
            Some(entrou) => {
                // Guarda o que entrou de verdade (o reserva, se o
                // do arquivo falhou); o que nao entrou e era nosso
                // e destruido, nao reusado depois.
                let entrou_proprio = proprio && entrou == icone;
                if proprio && entrou != icone {
                    // SAFETY: icone carregado por nos e nao usado.
                    let _ = unsafe { DestroyIcon(icone) };
                }
                if let Ok(mut guarda) = ICONE_BANDEJA.lock() {
                    *guarda = Some((entrou.0 as isize, entrou_proprio));
                }
            }
            None => {
                if proprio {
                    // SAFETY: idem.
                    let _ = unsafe { DestroyIcon(icone) };
                }
                let _ = aviso_pronto.send(0);
                // SAFETY: janela desta thread, sem icone confirmado.
                let _ = unsafe { DestroyWindow(hwnd) };
                laco_mensagens();
                return;
            }
        }
        if cancelar.load(Ordering::Relaxed) {
            let _ = aviso_pronto.send(0);
            // SAFETY: idem; WM_DESTROY remove icone e limpa tudo.
            let _ = unsafe { DestroyWindow(hwnd) };
            laco_mensagens();
            return;
        }
        let _ = aviso_pronto.send(hwnd.0 as isize);
        laco_mensagens();
    }

    /// NIM_ADD conferido, com reserva no icone padrao. Devolve o
    /// icone que entrou, nao o que se tentou.
    fn adicionar_icone(hwnd: HWND, icone: HICON) -> Option<HICON> {
        let mut dados = dados_icone(hwnd, icone);
        // SAFETY: `dados` vivo com cbSize preenchido.
        if unsafe { Shell_NotifyIconW(NIM_ADD, &dados) }.as_bool() {
            return Some(icone);
        }
        dados.hIcon = icone_padrao();
        // SAFETY: mesma estrutura, icone trocado.
        if unsafe { Shell_NotifyIconW(NIM_ADD, &dados) }.as_bool() {
            Some(dados.hIcon)
        } else {
            None
        }
    }

    /// (icone, e nosso?) — do arquivo e nosso e se destroi ao
    /// sair; o padrao do sistema nao se destroi.
    fn carregar_icone(caminho: Option<&Path>) -> (HICON, bool) {
        if let Some(caminho) = caminho {
            let caminho_largo = texto_largo(&caminho.to_string_lossy());
            // SAFETY: caminho vivo; LR_LOADFROMFILE le o .ico.
            if let Ok(handle) = unsafe {
                LoadImageW(
                    None,
                    pcwstr(&caminho_largo),
                    IMAGE_ICON,
                    16,
                    16,
                    LR_LOADFROMFILE,
                )
            } {
                if !handle.is_invalid() {
                    return (HICON(handle.0), true);
                }
            }
        }
        (icone_padrao(), false)
    }

    fn icone_padrao() -> HICON {
        // SAFETY: recurso padrao do sistema.
        unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default()
    }

    fn dados_icone(hwnd: HWND, icone: HICON) -> NOTIFYICONDATAW {
        let mut dados = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ID_ICONE,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_CALLBACK,
            hIcon: icone,
            ..Default::default()
        };
        for (destino, caractere) in dados.szTip.iter_mut().zip(dica_estado().encode_utf16()) {
            *destino = caractere;
        }
        dados
    }

    unsafe extern "system" fn procedimento_janela(
        hwnd: HWND,
        mensagem: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if mensagem != 0 && mensagem == TASKBAR_CREATED.load(Ordering::Relaxed) {
            // Explorer reiniciou: recria com o icone guardado e
            // atualiza o guardado para o que entrou.
            if let Some(entrou) = adicionar_icone(hwnd, icone_guardado()) {
                if let Ok(mut guarda) = ICONE_BANDEJA.lock() {
                    let proprio = guarda.map(|(h, p)| p && h == entrou.0 as isize).unwrap_or(false);
                    *guarda = Some((entrou.0 as isize, proprio));
                }
            }
            return LRESULT(0);
        }
        match mensagem {
            TRAY_CALLBACK => {
                match lparam.0 as u32 {
                    WM_LBUTTONDBLCLK => enviar(EventoBandeja::Abrir),
                    WM_RBUTTONUP => mostrar_menu(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                match wparam.0 & 0xFFFF {
                    MENU_ABRIR => enviar(EventoBandeja::Abrir),
                    MENU_CONFIG => enviar(EventoBandeja::Configuracoes),
                    MENU_ALTERNAR => enviar(EventoBandeja::AlternarFoco),
                    MENU_SAIR => enviar(EventoBandeja::Sair),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                // SAFETY: janela deste procedimento, thread dona.
                let _ = unsafe { DestroyWindow(hwnd) };
                LRESULT(0)
            }
            WM_DESTROY => {
                let dados = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: ID_ICONE,
                    ..Default::default()
                };
                // SAFETY: identifica o icone; NIM_DELETE remove.
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &dados) };
                // Estaticos limpos: nada aponta para HWND/icone
                // mortos depois daqui.
                let _ = JANELA_BANDEJA.compare_exchange(
                    hwnd.0 as isize,
                    0,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
                if let Ok(mut guarda) = ICONE_BANDEJA.lock() {
                    if let Some((icone, proprio)) = guarda.take() {
                        if proprio {
                            // SAFETY: icone carregado por nos.
                            let _ = unsafe {
                                DestroyIcon(HICON(icone as *mut std::ffi::c_void))
                            };
                        }
                    }
                }
                limpar_remetente();
                // SAFETY: encerra o laco desta thread.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => {
                // SAFETY: repasse padrao.
                unsafe { DefWindowProcW(hwnd, mensagem, wparam, lparam) }
            }
        }
    }

    fn mostrar_menu(hwnd: HWND) {
        // SAFETY: menu popup vazio, destruido no fim.
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
            return;
        };
        let rotulo_alternar = if FOCO_ATIVO.load(Ordering::Relaxed) {
            "Desativar foco"
        } else {
            "Ativar foco"
        };
        let itens: [(usize, Option<&str>); 6] = [
            (MENU_ABRIR, Some("Abrir o Modo Foco")),
            (MENU_CONFIG, Some("Configurações")),
            (0, None),
            (MENU_ALTERNAR, Some(rotulo_alternar)),
            (0, None),
            (MENU_SAIR, Some("Sair do Modo Foco")),
        ];
        for (id, rotulo) in itens {
            match rotulo {
                Some(texto) => {
                    let texto_largo = texto_largo(texto);
                    // SAFETY: menu e texto vivos; Windows copia.
                    let _ = unsafe { AppendMenuW(menu, MF_STRING, id, pcwstr(&texto_largo)) };
                }
                None => {
                    // SAFETY: separador sem texto.
                    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
                }
            }
        }
        let mut ponto = POINT::default();
        // SAFETY: ponto vivo.
        let _ = unsafe { GetCursorPos(&mut ponto) };
        // SAFETY: menu fecha ao clicar fora.
        let _ = unsafe { SetForegroundWindow(hwnd) };
        // SAFETY: menu/janela/posicao vivos; comando volta como
        // WM_COMMAND para esta janela.
        let _ = unsafe {
            TrackPopupMenu(menu, TPM_RIGHTBUTTON, ponto.x, ponto.y, None, hwnd, None)
        };
        // SAFETY: menu criado acima.
        let _ = unsafe { DestroyMenu(menu) };
        // SAFETY: mensagem vazia para a propria janela.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };
    }

    pub(super) fn remover_bandeja(
        hwnd: isize,
        cancelar: &Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    ) {
        cancelar.store(true, Ordering::Relaxed);
        if hwnd != 0 {
            // SAFETY: HWND da thread da bandeja; WM_CLOSE faz ela
            // remover o icone, limpar estaticos e sair.
            let _ = unsafe {
                PostMessageW(
                    Some(HWND(hwnd as *mut std::ffi::c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
        limpar_remetente();
        if let Some(thread) = thread {
            recolher(thread);
        }
    }

    pub(super) fn criar_atalho() -> Option<(AtalhoGlobal, Receiver<EventoBandeja>)> {
        let (remetente, receptor) = channel::<EventoBandeja>();
        let cancelar = Arc::new(AtomicBool::new(false));
        let cancelar_thread = cancelar.clone();
        let (aviso_pronto, espera_pronto) = sync_channel::<u32>(1);
        let thread = std::thread::Builder::new()
            .name("modo-foco-atalho".to_string())
            .spawn(move || rodar_atalho(remetente, aviso_pronto, cancelar_thread));
        let thread = match thread {
            Ok(thread) => thread,
            Err(_) => return None,
        };
        match espera_pronto.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(thread_id) if thread_id != 0 => Some((
                AtalhoGlobal {
                    thread_id,
                    cancelar,
                    thread: Some(thread),
                },
                receptor,
            )),
            _ => {
                // Timeout: cancela e recolhe; atalho nao nasce orfao.
                cancelar.store(true, Ordering::Relaxed);
                recolher(thread);
                None
            }
        }
    }

    fn rodar_atalho(
        remetente: Sender<EventoBandeja>,
        aviso_pronto: SyncSender<u32>,
        cancelar: Arc<AtomicBool>,
    ) {
        // SAFETY: atalho da thread, valores documentados.
        let registrado =
            unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x46) }.is_ok();
        if !registrado {
            let _ = aviso_pronto.send(0);
            return;
        }
        if cancelar.load(Ordering::Relaxed) {
            // SAFETY: desregistra o que acabou de registrar.
            let _ = unsafe { UnregisterHotKey(None, 1) };
            let _ = aviso_pronto.send(0);
            return;
        }
        // SAFETY: id da thread atual.
        let thread_id = unsafe { GetCurrentThreadId() };
        let _ = aviso_pronto.send(thread_id);
        let mut mensagem = MSG::default();
        loop {
            // SAFETY: mensagem viva; retorno <= 0 e fim/erro.
            let retorno = unsafe { GetMessageW(&mut mensagem, None, 0, 0) };
            if retorno.0 <= 0 {
                break;
            }
            if mensagem.message == WM_HOTKEY && !cancelar.load(Ordering::Relaxed) {
                let _ = remetente.send(EventoBandeja::AlternarFoco);
            }
        }
        // SAFETY: desregistra antes de terminar.
        let _ = unsafe { UnregisterHotKey(None, 1) };
    }

    pub(super) fn remover_atalho(
        thread_id: u32,
        cancelar: &Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    ) {
        cancelar.store(true, Ordering::Relaxed);
        if thread_id != 0 {
            // SAFETY: WM_QUIT acorda o GetMessageW da thread.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
        if let Some(thread) = thread {
            recolher(thread);
        }
    }

    fn laco_mensagens() {
        let mut mensagem = MSG::default();
        loop {
            // SAFETY: mensagem viva; retorno <= 0 e fim/erro.
            let retorno = unsafe { GetMessageW(&mut mensagem, None, 0, 0) };
            if retorno.0 <= 0 {
                break;
            }
            // SAFETY: traduz e despacha a mensagem recebida.
            unsafe {
                let _ = TranslateMessage(&mensagem);
                DispatchMessageW(&mensagem);
            }
        }
    }
}
