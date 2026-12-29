//! Ativar/desativar pela tela, timer, listas, cabeçalho vivo, fechar e sair.

use super::*;

impl Janela {
    /// Alterna o foco com confirmação do que vai fechar (mantém título
    /// "Ativar foco" e botão "Sim" exigidos pelo teste geral externo).
    pub(crate) fn alternar_foco(&mut self, confirmar: bool) {
        if self.ponte.foco_ativo {
            self.ponte.desativar_foco();
            self.depois_alternar();
            self.mostrar_pendentes();
            return;
        }
        match self.ponte.o_que_vai_fechar() {
            Ok(nomes) => {
                if confirmar && !nomes.is_empty() {
                    let lista = nomes
                        .iter()
                        .take(25)
                        .map(|n| format!("- {n}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let extra = if nomes.len() > 25 {
                        format!("\n... e mais {}", nomes.len() - 25)
                    } else {
                        String::new()
                    };
                    let aviso_webview = if nomes.iter().any(|n| n.starts_with("WebView2")) {
                        "\nAviso: páginas dentro de aplicativos (WebView2) fecham junto com o aplicativo principal, nunca sozinhas com ele aberto."
                    } else {
                        ""
                    };
                    if !perguntar_sim_nao(
                        self.hwnd,
                        "Ativar foco",
                        &format!(
                            "Fechar estes aplicativos?\n\n{lista}{extra}{aviso_webview}\n\n\
                             Quem tiver trabalho não salvo vai pedir para salvar antes."
                        ),
                    ) {
                        return;
                    }
                }
                match self.ponte.ativar_foco() {
                    Ok(()) => self.depois_alternar(),
                    Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
                }
            }
            Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
        }
    }

    pub(crate) fn depois_alternar(&mut self) {
        if !self.ponte.foco_ativo && self.cartao.is_none() {
            self.iniciar_cartao_inicial();
        }
        if let Some(bandeja) = &self.bandeja {
            bandeja.definir_foco_ativo(self.ponte.foco_ativo);
        }
        self.atualizar_cabecalho();
        self.reconstruir_pagina(0);
        self.refresh_listas(true);
    }

    pub(crate) fn mostrar_pendentes(&mut self) {
        if self.ponte.foco_ativo {
            return;
        }
        let pendentes = self.ponte.tomar_pendentes();
        if !pendentes.is_empty() {
            mensagem(
                self.hwnd,
                "Válvula de escape",
                &format!("Avisos que ficaram esperando:\n\n{}", pendentes.join("\n\n")),
            );
        }
    }

    pub(crate) fn fechar_janela(&mut self) {
        // SAFETY: janela viva.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    pub(crate) fn sair_de_verdade(&mut self) {
        if self.ponte.foco_ativo {
            if !perguntar_sim_nao(
                self.hwnd,
                "Modo Foco",
                "O foco está ativo. Desativar o foco, restaurando tudo, e sair?",
            ) {
                return;
            }
            self.ponte.desativar_foco();
        }
        self.ponte.encerrar();
        self.fechar_janela();
    }

    pub(crate) fn mostrar_janela(&mut self) {
        // SAFETY: janela viva.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    /// Timer de 500ms: eventos da trabalhadora, bandeja/atalho global,
    /// sinal de segunda instância, listas, memória do cabeçalho e ofertas.
    pub(crate) fn timer(&mut self) {
        if self.redimensionando {
            self.redimensionando = false;
            self.posicionar_cabecalho_e_barra();
            self.posicionar_abas();
            self.reconstruir_todas();
            self.posicionar_cartao();
        }
        let mudou = self.ponte.processar_eventos();
        if mudou {
            self.atualizar_cabecalho();
            self.refresh_listas(false);
            if let Some(bandeja) = &self.bandeja {
                bandeja.definir_foco_ativo(self.ponte.foco_ativo);
            }
        }
        // Bandeja e atalho global (Ctrl+Alt+F não traz janela à frente).
        let mut eventos_bandeja: Vec<EventoBandeja> = Vec::new();
        for rx in &self.eventos_bandeja {
            while let Ok(evento) = rx.try_recv() {
                eventos_bandeja.push(evento);
            }
        }
        for evento in eventos_bandeja {
            match evento {
                EventoBandeja::Abrir => self.mostrar_janela(),
                EventoBandeja::Configuracoes => {
                    self.mostrar_janela();
                    self.mostrar_aba(4);
                }
                EventoBandeja::AlternarFoco => self.alternar_foco(true),
                EventoBandeja::Sair => self.sair_de_verdade(),
            }
        }
        // Segunda instância pediu para mostrar a janela.
        let sinal = self.ponte.pasta_dados.join("mostrar-janela.txt");
        if sinal.exists() {
            let _ = std::fs::remove_file(&sinal);
            self.mostrar_janela();
        }
        // Atualização conferida em thread (rede não trava a janela).
        if let Some(rx) = &self.atualizacao_rx {
            if let Ok(resultado) = rx.try_recv() {
                self.atualizacao_rx = None;
                if let Some(disponivel) = resultado {
                    self.receber_atualizacao(disponivel);
                }
            }
        }
        if !self.ponte.foco_ativo
            && !self.ponte.atualizando
            && self.atualizacao_rx.is_none()
            && self.ponte.config_bool("perguntar_atualizacao_aberto", true)
            && update_due(
                self.ultima_conferencia,
                crate::ponte::agora_epoch(),
                update_interval_minutes(&self.ponte.config),
            )
        {
            self.conferir_atualizacao(false);
        }
        // Memória do cabeçalho e listas vivas a cada 5 segundos.
        if self.ultimo_refresh.elapsed() >= std::time::Duration::from_secs(5) {
            self.ultimo_refresh = std::time::Instant::now();
            self.atualizar_cabecalho();
            self.refresh_listas(false);
        }
        // Ofertas de vínculo/jogo: uma de cada vez, sem cartão/modal.
        if self.cartao.is_none() && !self.modal_aberto && !self.ponte.foco_ativo {
            if let Some(oferta) = self.ponte.proxima_oferta() {
                self.mostrar_janela();
                self.perguntar_oferta(oferta);
            }
        }
        if self.ponte.saiu {
            self.fechar_janela();
        }
    }

    pub(crate) fn refresh_listas(&mut self, forcar: bool) {
        if forcar || self.registro_mostrado != self.ponte.registro.len() {
            if let Some(hwnd) = self.controle(ID_REGISTRO) {
                lista_preencher(hwnd, &self.ponte.registro);
                self.registro_mostrado = self.ponte.registro.len();
            }
        }
        let linhas = linhas_status_cpu(
            &self.ponte.limitados_status,
            &self.ponte.desistidos,
            self.ponte.foco_ativo,
            self.ponte.limitador_ligado(),
            &self.ponte.erro_limitador,
            &self.ponte.limitados_historico,
        );
        let assinatura = linhas.join("\n");
        if forcar || assinatura != self.limitados_mostrados {
            if let Some(hwnd) = self.controle(ID_LIMITADOS) {
                lista_preencher(hwnd, &linhas);
                self.limitados_mostrados = assinatura;
            }
        }
        let registro_valvula = self.ponte.registro_valvula();
        if forcar || registro_valvula.len() != self.valvula_mostrada {
            if let Some(hwnd) = self.controle(ID_VALVULA_REGISTRO) {
                lista_preencher(hwnd, &registro_valvula);
                self.valvula_mostrada = registro_valvula.len();
            }
        }
        if self.aba == 0 {
            let aplicativos = self.ponte.listar_aplicativos();
            let assinatura = aplicativos
                .iter()
                .map(|a| a.lower.clone())
                .collect::<Vec<_>>()
                .join("|");
            if assinatura != self.assinatura_foco {
                self.reconstruir_pagina(0);
            } else {
                for aplicativo in &aplicativos {
                    if let Some((hwnd, id)) = self
                        .linhas_foco
                        .iter()
                        .find(|(l, _, _)| *l == aplicativo.lower)
                        .map(|(_, hwnd, id)| (*hwnd, *id))
                    {
                        let texto_novo = super::paginas::texto_linha_foco(aplicativo);
                        if texto_controle(hwnd) != texto_novo {
                            definir_texto(hwnd, &texto_novo);
                        }
                        let deve_marcar = aplicativo.marcado || aplicativo.travado;
                        if self.marcado_ui(id) != deve_marcar {
                            self.marcados_ui.insert(id, deve_marcar);
                        }
                        // SAFETY: repinta a linha owner-drawn (texto/RAM/check).
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
            }
        }
        if self.aba == 1 {
            let aplicativos = self.ponte.listar_aplicativos();
            let assinatura = aplicativos
                .iter()
                .map(|a| a.lower.clone())
                .collect::<Vec<_>>()
                .join("|");
            if assinatura != self.assinatura_prioridade {
                self.reconstruir_pagina(1);
            }
        }
    }
}
