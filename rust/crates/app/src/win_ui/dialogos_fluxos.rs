//! Diálogos de exportação de perfis e de oferta de perfil.

use super::*;

pub(crate) fn dialogo_exportar(
    dono: HWND,
    rotulos: &[String],
    atual: &str,
) -> Option<(Vec<usize>, bool)> {
    let hwnd = criar_dialogo(dono, "Exportar perfil", 520, 460);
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
        24,
        -1,
    );
    let lista = controle_dialogo(
        hwnd,
        "LISTBOX",
        "",
        LBS_NOTIFY as u32 | LBS_EXTENDEDSEL as u32 | WS_BORDER.0 | WS_VSCROLL.0 | WS_TABSTOP.0,
        18,
        44,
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
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        312,
        140,
        32,
        20,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Desmarcar todos",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        166,
        312,
        170,
        32,
        21,
    );
    let juntar = controle_dialogo(
        hwnd,
        "BUTTON",
        "Juntar os perfis marcados num arquivo só",
        BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
        18,
        352,
        480,
        26,
        22,
    );
    definir_marcado(juntar, true);
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Exportar",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        390,
        140,
        34,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Cancelar",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        166,
        390,
        140,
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
    rodar_dialogo_exportar(dono, &mut estado, lista, juntar, rotulos.len());
    if estado.resultado == Some(0) {
        Some((estado.marcados, estado.juntar))
    } else {
        None
    }
}

pub(crate) fn rodar_dialogo_exportar(
    dono: HWND,
    estado: &mut Dialogo,
    lista: HWND,
    juntar: HWND,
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
        // SAFETY: mensagem do sistema.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        match estado.resultado {
            Some(20) => {
                estado.resultado = None;
                // SAFETY: lista viva.
                enviar(lista, 0x0185, WPARAM(1), LPARAM(-1));
            }
            Some(21) => {
                estado.resultado = None;
                // SAFETY: lista viva.
                enviar(lista, 0x0185, WPARAM(0), LPARAM(-1));
            }
            Some(0) => {
                estado.juntar = marcado(juntar);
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
    let hwnd = criar_dialogo(dono, "Ativar foco?", 540, 330);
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
    controle_dialogo(hwnd, "STATIC", &texto, SS_LEFT, 18, 16, 500, 44, -1);
    controle_dialogo(hwnd, "STATIC", "Perfil de foco:", SS_LEFT, 18, 70, 140, 24, -1);
    let combo_perfil = controle_dialogo(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
        160,
        66,
        340,
        220,
        10,
    );
    for nome in perfis {
        let nome_largo = largo(nome);
        // SAFETY: combo vivo.
        enviar(
                combo_perfil,
                0x0143,
                WPARAM(0),
                LPARAM(nome_largo.as_ptr() as isize),
            );
    }
    let indice_perfil = perfis.iter().position(|n| n == &oferta.perfil).unwrap_or(0);
    definir_selecao_combo(combo_perfil, indice_perfil as i32);
    controle_dialogo(
        hwnd,
        "STATIC",
        "Prioridade:",
        SS_LEFT,
        18,
        112,
        140,
        24,
        -1,
    );
    let combo_prioridade = controle_dialogo(
        hwnd,
        "COMBOBOX",
        "",
        CBS_DROPDOWNLIST as u32 | WS_TABSTOP.0 | WS_VSCROLL.0,
        160,
        108,
        340,
        220,
        11,
    );
    let mut opcoes_prioridade = vec!["Nenhum".to_string()];
    opcoes_prioridade.extend(prioridades.iter().cloned());
    for nome in &opcoes_prioridade {
        let nome_largo = largo(nome);
        // SAFETY: combo vivo.
        enviar(
                combo_prioridade,
                0x0143,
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
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Ativar foco",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        18,
        170,
        160,
        36,
        0,
    );
    controle_dialogo(
        hwnd,
        "BUTTON",
        "Agora não",
        BS_PUSHBUTTON as u32 | WS_TABSTOP.0,
        186,
        170,
        160,
        36,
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
        // Lê escolhas antes de despachar o clique que fecha.
        let indice_perfil = selecao_combo(combo_perfil).max(0) as usize;
        let indice_prioridade = selecao_combo(combo_prioridade).max(0) as usize;
        estado.perfil = perfis
            .get(indice_perfil)
            .cloned()
            .unwrap_or_default();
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
    // SAFETY: estrutura viva; buffer de caminho vivo durante o diálogo.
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
    // Salvar como: o nome escolhido vira a pasta de destino dos
    // arquivos exportados (a pasta do caminho escolhido).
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
