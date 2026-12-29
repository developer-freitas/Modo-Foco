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
    /// "Fechar" no menu.
    Sair,
}

/// Icone na bandeja. Derrubar o valor remove o icone e encerra a thread
/// dele. So faz sentido um por processo, como no Python.
pub struct Bandeja {
    #[cfg(windows)]
    hwnd: isize,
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
            imp::remover_bandeja(self.hwnd);
        }
    }
}

/// Atalho global Ctrl+Alt+F, que alterna o foco de qualquer lugar sem
/// abrir a janela. Derrubar o valor desregistra o atalho e encerra a
/// thread dele.
pub struct AtalhoGlobal {
    #[cfg(windows)]
    thread_id: u32,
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
            imp::remover_atalho(self.thread_id);
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
    use std::sync::Mutex;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, LoadImageW,
        PostMessageW, PostQuitMessage, PostThreadMessageW, RegisterClassW, SetForegroundWindow,
        TrackPopupMenu, TranslateMessage, HICON, IDI_APPLICATION, IMAGE_ICON, LR_LOADFROMFILE,
        MF_SEPARATOR, MF_STRING, MSG, TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
        WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_NULL, WM_QUIT,
        WM_RBUTTONUP, WNDCLASSW,
    };

    use super::{AtalhoGlobal, Bandeja, EventoBandeja};
    use crate::comum::{pcwstr, texto_largo};

    /// Mensagem de retorno do icone (WM_APP + 1, o `TRAY_CALLBACK`).
    const TRAY_CALLBACK: u32 = WM_APP + 1;
    const MENU_ABRIR: usize = 1001;
    const MENU_SAIR: usize = 1002;
    const MENU_CONFIG: usize = 1003;
    const MENU_ALTERNAR: usize = 1004;
    const ID_ICONE: u32 = 1;

    /// Canal para a interface. O procedimento de janela e uma funcao solta
    /// do Win32, sem lugar para guardar estado: o remetente e o estado do
    /// foco moram nestes dois estaticos, como o `self.events`/`self.state`
    /// do Python. Um icone por processo, entao um remetente basta.
    static REMETENTE: Mutex<Option<Sender<EventoBandeja>>> = Mutex::new(None);
    static FOCO_ATIVO: AtomicBool = AtomicBool::new(false);

    fn enviar(evento: EventoBandeja) {
        if let Ok(guard) = REMETENTE.lock() {
            if let Some(remetente) = guard.as_ref() {
                let _ = remetente.send(evento);
            }
        }
    }

    pub(super) fn definir_foco_ativo(ativo: bool) {
        FOCO_ATIVO.store(ativo, Ordering::Relaxed);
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
        let (aviso_pronto, espera_pronto) = sync_channel::<isize>(1);
        let thread = std::thread::Builder::new()
            .name("modo-foco-bandeja".to_string())
            .spawn(move || rodar_bandeja(caminho, aviso_pronto));
        if thread.is_err() {
            limpar_remetente();
            return None;
        }
        // A thread avisa o HWND assim que a janela existe (0 se falhou);
        // esperar aqui garante que derrubar a Bandeja logo em seguida ja
        // tem janela para fechar.
        match espera_pronto.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(hwnd) if hwnd != 0 => Some((Bandeja { hwnd }, receptor)),
            _ => {
                limpar_remetente();
                None
            }
        }
    }

    fn limpar_remetente() {
        if let Ok(mut guard) = REMETENTE.lock() {
            *guard = None;
        }
    }

    fn rodar_bandeja(caminho_icone: Option<PathBuf>, aviso_pronto: SyncSender<isize>) {
        // SAFETY: nome nulo devolve o modulo do proprio executavel, sem
        // ponteiros envolvidos.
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
        // SAFETY: `definicao` e a estrutura viva e o nome da classe vive
        // ate a chamada terminar. Retorno 0 pode ser "classe ja
        // registrada" (segunda bandeja no mesmo processo): a criacao da
        // janela abaixo e quem decide se deu certo.
        let _ = unsafe { RegisterClassW(&definicao) };
        // SAFETY: classe e titulo vivos ate a chamada terminar; janela
        // escondida de tamanho zero, sem pai nem menu, como no Python.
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
        let icone = carregar_icone(caminho_icone.as_deref());
        let mut dados = dados_icone(hwnd, icone);
        // SAFETY: `dados` e a estrutura viva com cbSize preenchido; o
        // Windows copia o que precisa para a bandeja.
        let adicionado = unsafe { Shell_NotifyIconW(NIM_ADD, &dados) }.as_bool();
        if !adicionado {
            // Sem icone valido o Windows recusa calado: tenta de novo com
            // o icone padrao do sistema, igual ao Python.
            dados.hIcon = icone_padrao();
            // SAFETY: mesma estrutura viva, so com o icone trocado.
            let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &dados) };
        }
        let _ = aviso_pronto.send(hwnd.0 as isize);
        laco_mensagens();
    }

    fn carregar_icone(caminho: Option<&Path>) -> HICON {
        if let Some(caminho) = caminho {
            let caminho_largo = texto_largo(&caminho.to_string_lossy());
            // SAFETY: `caminho_largo` vive ate a chamada terminar;
            // LR_LOADFROMFILE le o .ico do disco no tamanho pedido.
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
                    return HICON(handle.0);
                }
            }
        }
        icone_padrao()
    }

    fn icone_padrao() -> HICON {
        // SAFETY: IDI_APPLICATION e o recurso padrao do sistema, sem
        // ponteiros do chamador.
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
        for (destino, caractere) in dados.szTip.iter_mut().zip("Modo Foco".encode_utf16()) {
            *destino = caractere;
        }
        dados
    }

    /// Procedimento da janela escondida. Roda na thread da bandeja.
    unsafe extern "system" fn procedimento_janela(
        hwnd: HWND,
        mensagem: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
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
                // SAFETY: `hwnd` e a janela deste procedimento, na thread
                // dona dela; destruir aqui dispara o WM_DESTROY abaixo.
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
                // SAFETY: `dados` identifica o icone (janela + id) e vive
                // ate a chamada terminar; NIM_DELETE e o `remove` do
                // Python.
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &dados) };
                // SAFETY: encerra o laco de mensagens desta thread, que e
                // a dona da janela.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => {
                // SAFETY: repasse padrao das mensagens nao tratadas, com
                // os mesmos parametros recebidos.
                unsafe { DefWindowProcW(hwnd, mensagem, wparam, lparam) }
            }
        }
    }

    fn mostrar_menu(hwnd: HWND) {
        // SAFETY: cria um menu popup vazio; o handle passa a ser nosso e
        // e destruido no fim desta funcao.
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
            (MENU_SAIR, Some("Fechar")),
        ];
        for (id, rotulo) in itens {
            match rotulo {
                Some(texto) => {
                    let texto_largo = texto_largo(texto);
                    // SAFETY: menu vivo e texto vivo ate a chamada
                    // terminar; o Windows copia o rotulo.
                    let _ = unsafe { AppendMenuW(menu, MF_STRING, id, pcwstr(&texto_largo)) };
                }
                None => {
                    // SAFETY: separador nao usa texto nem id.
                    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
                }
            }
        }
        let mut ponto = POINT::default();
        // SAFETY: `ponto` e um POINT vivo; o Windows escreve a posicao do
        // cursor nele.
        let _ = unsafe { GetCursorPos(&mut ponto) };
        // SAFETY: traz a janela escondida para a frente para o menu
        // fechar ao clicar fora, como no Python.
        let _ = unsafe { SetForegroundWindow(hwnd) };
        // SAFETY: menu, janela e posicao vivos durante a chamada; o
        // comando escolhido volta como WM_COMMAND para esta janela.
        let _ = unsafe {
            TrackPopupMenu(menu, TPM_RIGHTBUTTON, ponto.x, ponto.y, None, hwnd, None)
        };
        // SAFETY: menu criado acima e nao usado depois daqui.
        let _ = unsafe { DestroyMenu(menu) };
        // Truque padrao para o menu dispensar direito no proximo clique.
        // SAFETY: mensagem vazia para a propria janela escondida.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };
    }

    pub(super) fn remover_bandeja(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        // SAFETY: o HWND veio da thread da bandeja; se ela ja encerrou, o
        // post apenas falha. WM_CLOSE faz a thread remover o icone e
        // sair do laco de mensagens.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(hwnd as *mut std::ffi::c_void)),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            )
        };
        limpar_remetente();
    }

    pub(super) fn criar_atalho() -> Option<(AtalhoGlobal, Receiver<EventoBandeja>)> {
        let (remetente, receptor) = channel::<EventoBandeja>();
        let (aviso_pronto, espera_pronto) = sync_channel::<u32>(1);
        let thread = std::thread::Builder::new()
            .name("modo-foco-atalho".to_string())
            .spawn(move || rodar_atalho(remetente, aviso_pronto));
        if thread.is_err() {
            return None;
        }
        match espera_pronto.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(thread_id) if thread_id != 0 => Some((AtalhoGlobal { thread_id }, receptor)),
            _ => None,
        }
    }

    fn rodar_atalho(remetente: Sender<EventoBandeja>, aviso_pronto: SyncSender<u32>) {
        // Ctrl+Alt+F (0x46), id 1, igual ao Python.
        // SAFETY: sem janela, o atalho e da thread; modificadores e tecla
        // sao valores documentados.
        let registrado =
            unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT, 0x46) }.is_ok();
        if !registrado {
            let _ = aviso_pronto.send(0);
            return;
        }
        // SAFETY: devolve o id da thread atual, sem ponteiros.
        let thread_id = unsafe { GetCurrentThreadId() };
        let _ = aviso_pronto.send(thread_id);
        let mut mensagem = MSG::default();
        loop {
            // SAFETY: `mensagem` e a estrutura viva que recebe cada
            // mensagem da thread; retorno <= 0 e WM_QUIT ou erro.
            let retorno = unsafe { GetMessageW(&mut mensagem, None, 0, 0) };
            if retorno.0 <= 0 {
                break;
            }
            if mensagem.message == WM_HOTKEY {
                let _ = remetente.send(EventoBandeja::AlternarFoco);
            }
        }
        // SAFETY: desregistra o atalho criado nesta thread, antes de ela
        // terminar.
        let _ = unsafe { UnregisterHotKey(None, 1) };
    }

    pub(super) fn remover_atalho(thread_id: u32) {
        if thread_id == 0 {
            return;
        }
        // SAFETY: WM_QUIT para a thread do atalho faz o GetMessageW dela
        // voltar e desregistrar o Ctrl+Alt+F; se ela ja terminou, o post
        // apenas falha.
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }

    fn laco_mensagens() {
        let mut mensagem = MSG::default();
        loop {
            // SAFETY: `mensagem` e a estrutura viva que recebe cada
            // mensagem; retorno <= 0 e WM_QUIT (PostQuitMessage no
            // WM_DESTROY) ou erro, e encerra a thread.
            let retorno = unsafe { GetMessageW(&mut mensagem, None, 0, 0) };
            if retorno.0 <= 0 {
                break;
            }
            // SAFETY: traduz e despacha a mensagem que acabou de chegar
            // para o procedimento da janela dela.
            unsafe {
                let _ = TranslateMessage(&mensagem);
                DispatchMessageW(&mensagem);
            }
        }
    }
}
