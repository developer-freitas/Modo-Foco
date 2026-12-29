//! Diálogos de exportação de perfis e de oferta de perfil com suporte a Escape,
//! usando a paleta escura #161b22/#1b222c e botões owner-drawn consistentes.

use super::*;

pub(crate) fn dialogo_exportar(
    dono: HWND,
    rotulos: &[String],
    atual: &str,
) -> Option<(Vec<usize>, bool)> {
    let hwnd = criar_dialogo(dono, "Exportar perfil", 520, 472);
    if hwnd.is_invalid() {
        return None;
    }
    controle_dialogo(
        hwnd,
        "STATIC",
        "Marque os perfis para exportar (do jeito que estão salvos):",
        SS_LEFT,
        18,
        14,
        480,
        22,
        -1,
    );
    let lista = controle_dialogo(
        hwnd,
        "LISTBOX",
        "",
        LBS_NOTIFY as u32 | LBS_EXTENDEDSEL as u32 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0,
        18,
        42,
        480,
        260,
        10,
    );
    for (indice, rotulo) in rotulos.iter().enumerate() {
        lista_adicionar(lista, rotulo);
        if rotulo == atual {
            enviar(lista, 0x0185, WPARAM(1), LPARAM(indice as isize)); // LB_SETSEL
        }
    }
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Marcar todos",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        18,
        312,
        136,
        30,
        20,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Desmarcar todos",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        162,
        312,
        158,
        30,
        21,
    );
    let juntar = controle_dialogo(
        hwnd,
        "BUTTON",
        "Juntar os perfis marcados num arquivo só",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        18,
        352,
        480,
        26,
        22,
    );
    let _ = juntar;
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Exportar",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        18,
        390,
        136,
        32,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Cancelar",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        162,
        390,
        136,
        32,
        1,
    );
    let mut estado = Dialogo {
        resultado: None,
        texto: String::new(),
        marcados: Vec::new(),
        juntar: true,
        perfil: String::new(),
        prioridade: None,
    };
    rodar_dialogo_exportar(dono, hwnd, &mut estado, lista, rotulos.len());
    if estado.resultado == Some(0) {
        Some((estado.marcados, estado.juntar))
    } else {
        None
    }
}

pub(crate) fn rodar_dialogo_exportar(
    dono: HWND,
    dialogo_hwnd: HWND,
    estado: &mut Dialogo,
    lista: HWND,
    total: usize,
) {
    // SAFETY: modal com botões Marcar/Desmarcar que não fecham.
    unsafe {
        let _ = EnableWindow(dono, false);
        DIALOGO_PTR = estado;
    }
    let mut msg = MSG::default();
    loop {
        // SAFETY: laço modal.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE {
            estado.resultado = Some(-1);
            unsafe {
                let _ = DestroyWindow(dialogo_hwnd);
            }
            break;
        }
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        match estado.resultado {
            Some(20) => {
                estado.resultado = None;
                enviar(lista, 0x0185, WPARAM(1), LPARAM(-1)); // LB_SETSEL
            }
            Some(21) => {
                estado.resultado = None;
                enviar(lista, 0x0185, WPARAM(0), LPARAM(-1)); // LB_SETSEL
            }
            Some(0) => {
                estado.marcados = (0..total)
                    .filter(|indice| {
                        enviar(lista, 0x0187, WPARAM(*indice), LPARAM(0)).0 > 0 // LB_GETSEL
                    })
                    .collect();
                break;
            }
            Some(_) => break,
            None => {}
        }
    }
    // SAFETY: reabilita a dona.
    unsafe {
        DIALOGO_PTR = std::ptr::null_mut();
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
    }
}

pub(crate) fn dialogo_oferta(
    dono: HWND,
    oferta: &Oferta,
    perfis: &[String],
    prioridades: &[String],
) -> Option<(String, Option<String>)> {
    let hwnd = criar_dialogo(dono, "Ativar foco?", 540, 266);
    if hwnd.is_invalid() {
        return None;
    }
    let texto = if oferta.jogo {
        format!(
            "{} abriu. Quer ativar o foco com qual perfil?",
            oferta.aplicativo
        )
    } else {
        format!(
            "{} abriu e está vinculado a um perfil. Quer ativar o foco?",
            oferta.aplicativo
        )
    };
    let h_texto = medir_altura_texto(hwnd, fonte_dialogo(), &texto, 496).max(24);
    controle_dialogo(hwnd, "STATIC", &texto, SS_LEFT, 18, 16, 496, h_texto, -1);
    let y_p = 24 + h_texto + 8;
    controle_dialogo(hwnd, "STATIC", "Perfil de foco:", SS_LEFT, 18, y_p + 4, 136, 22, -1);
    let combo_perfil = controle_dialogo(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
        158,
        y_p,
        352,
        220,
        10,
    );
    for nome in perfis {
        let nome_largo = largo(nome);
        enviar(
            combo_perfil,
            0x0143, // CB_ADDSTRING
            WPARAM(0),
            LPARAM(nome_largo.as_ptr() as isize),
        );
    }
    let indice_perfil = perfis.iter().position(|n| n == &oferta.perfil).unwrap_or(0);
    definir_selecao_combo(combo_perfil, indice_perfil as i32);
    let y_pr = y_p + 42;
    controle_dialogo(hwnd, "STATIC", "Prioridade:", SS_LEFT, 18, y_pr + 4, 136, 22, -1);
    let combo_prioridade = controle_dialogo(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
        158,
        y_pr,
        352,
        220,
        11,
    );
    let mut opcoes_prioridade = vec!["Nenhum".to_string()];
    opcoes_prioridade.extend(prioridades.iter().cloned());
    for nome in &opcoes_prioridade {
        let nome_largo = largo(nome);
        enviar(
            combo_prioridade,
            0x0143, // CB_ADDSTRING
            WPARAM(0),
            LPARAM(nome_largo.as_ptr() as isize),
        );
    }
    let indice_prioridade = oferta
        .prioridade
        .as_ref()
        .and_then(|p| opcoes_prioridade.iter().position(|n| n == p))
        .unwrap_or(0);
    definir_selecao_combo(combo_prioridade, indice_prioridade as i32);
    let y_btn = y_pr + 54;
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Ativar foco",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        18,
        y_btn,
        150,
        34,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Agora não",
        BS_OWNERDRAW as u32 | WS_TABSTOP.0,
        176,
        y_btn,
        150,
        34,
        1,
    );
    let mut estado = Dialogo {
        resultado: None,
        texto: String::new(),
        marcados: Vec::new(),
        juntar: true,
        perfil: String::new(),
        prioridade: None,
    };
    rodar_dialogo_oferta(
        dono,
        hwnd,
        &mut estado,
        combo_perfil,
        combo_prioridade,
        perfis,
        &opcoes_prioridade,
    );
    if estado.resultado == Some(0) {
        Some((estado.perfil, estado.prioridade))
    } else {
        None
    }
}

pub(crate) fn rodar_dialogo_oferta(
    dono: HWND,
    dialogo_hwnd: HWND,
    estado: &mut Dialogo,
    combo_perfil: HWND,
    combo_prioridade: HWND,
    perfis: &[String],
    opcoes_prioridade: &[String],
) {
    // SAFETY: modal; lê combos antes de fechar de verdade.
    unsafe {
        let _ = EnableWindow(dono, false);
        DIALOGO_PTR = estado;
    }
    let mut msg = MSG::default();
    loop {
        // SAFETY: laço modal.
        let resultado = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if resultado.0 <= 0 {
            break;
        }
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE {
            estado.resultado = Some(-1);
            unsafe {
                let _ = DestroyWindow(dialogo_hwnd);
            }
            break;
        }
        let indice_perfil = selecao_combo(combo_perfil).max(0) as usize;
        let indice_prioridade = selecao_combo(combo_prioridade).max(0) as usize;
        estado.perfil = perfis.get(indice_perfil).cloned().unwrap_or_default();
        estado.prioridade = if indice_prioridade == 0 {
            None
        } else {
            opcoes_prioridade.get(indice_prioridade).cloned()
        };
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if estado.resultado.is_some() {
            break;
        }
    }
    // SAFETY: reabilita a dona.
    unsafe {
        DIALOGO_PTR = std::ptr::null_mut();
        let _ = EnableWindow(dono, true);
        let _ = SetForegroundWindow(dono);
    }
}

pub(crate) fn dialogo_abrir_arquivo(dono: HWND) -> Option<PathBuf> {
    let mut caminho = vec![0u16; 1024];
    let filtro = largo("Perfil do Modo Foco (*.json)\0*.json\0Todos os arquivos\0*.*\0");
    let titulo = largo("Importar perfil");
    let mut arquivo = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: dono,
        lpstrFilter: pcwstr(&filtro),
        lpstrFile: PWSTR(caminho.as_mut_ptr()),
        nMaxFile: caminho.len() as u32,
        lpstrTitle: pcwstr(&titulo),
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };
    // SAFETY: estrutura e buffer vivos durante o diálogo.
    let ok = unsafe { GetOpenFileNameW(&mut arquivo) };
    if !ok.as_bool() {
        return None;
    }
    let texto = String::from_utf16_lossy(&caminho);
    let caminho_texto = texto.trim_end_matches('\0').to_string();
    if caminho_texto.is_empty() {
        None
    } else {
        Some(PathBuf::from(caminho_texto))
    }
}

pub(crate) fn dialogo_pasta(dono: HWND) -> Option<PathBuf> {
    let mut caminho = vec![0u16; 1024];
    let padrao = largo("modo-foco-perfis.json");
    caminho[..padrao.len()].copy_from_slice(&padrao);
    let filtro = largo("Perfil do Modo Foco (*.json)\0*.json\0");
    let titulo = largo("Exportar perfil — escolha a pasta");
    let mut arquivo = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: dono,
        lpstrFilter: pcwstr(&filtro),
        lpstrFile: PWSTR(caminho.as_mut_ptr()),
        nMaxFile: caminho.len() as u32,
        lpstrTitle: pcwstr(&titulo),
        Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_OVERWRITEPROMPT,
        ..Default::default()
    };
    // SAFETY: estrutura e buffer vivos durante o diálogo.
    let ok = unsafe { GetSaveFileNameW(&mut arquivo) };
    if !ok.as_bool() {
        return None;
    }
    let texto = String::from_utf16_lossy(&caminho);
    let caminho_texto = texto.trim_end_matches('\0').to_string();
    PathBuf::from(caminho_texto)
        .parent()
        .map(|p| p.to_path_buf())
}
