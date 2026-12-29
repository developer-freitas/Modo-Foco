//! Exportar/importar pela tela, ofertas de perfil e atualização.

use super::*;

impl Janela {
    // ---- exportar e importar -------------------------------------

    pub(crate) fn exportar(&mut self) {
        let disponiveis = self.ponte.exportacoes_disponiveis();
        if disponiveis.is_empty() {
            mensagem(self.hwnd, "Modo Foco", "Nenhum perfil para exportar.");
            return;
        }
        let rotulos: Vec<String> = disponiveis
            .iter()
            .map(|(tipo, nome, _)| {
                format!(
                    "{}: {}",
                    if tipo == "foco" { "Foco" } else { "Prioridade" },
                    nome
                )
            })
            .collect();
        let atual = format!("Foco: {}", self.ponte.perfil_atual);
        let Some((marcados, juntar)) =
            dialogo_exportar(self.hwnd, &rotulos, &atual)
        else {
            return;
        };
        if marcados.is_empty() {
            mensagem(self.hwnd, "Modo Foco", "Marque pelo menos um perfil.");
            return;
        }
        let escolhidos: Vec<(String, String)> = marcados
            .iter()
            .filter_map(|indice| {
                disponiveis
                    .get(*indice)
                    .map(|(tipo, nome, _)| (tipo.clone(), nome.clone()))
            })
            .collect();
        let Some(pasta) = dialogo_pasta(self.hwnd) else {
            return;
        };
        let mut substituir = false;
        if !juntar {
            let disponiveis = self.ponte.exportacoes_disponiveis();
            let conflito = escolhidos.iter().any(|(tipo, nome)| {
                disponiveis.iter().any(|(t, n, _)| t == tipo && n == nome)
                    && pasta
                        .join(crate::ponte::nome_arquivo_exportacao(tipo, nome))
                        .exists()
            });
            if conflito {
                match dialogo_botoes(
                    self.hwnd,
                    "Exportar perfil",
                    "Já existe arquivo com esse nome na pasta. Substituir ou guardar os dois?",
                    &["Substituir arquivos", "Guardar os dois", "Cancelar"],
                ) {
                    Some(0) => substituir = true,
                    Some(1) => {}
                    _ => return,
                }
            }
        }
        match self.ponte.exportar(&escolhidos, juntar, &pasta, substituir) {
            Ok(arquivos) => mensagem(
                self.hwnd,
                "Modo Foco",
                &format!(
                    "Exportado para:\n{}",
                    arquivos
                        .iter()
                        .map(|a| a.display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            ),
            Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
        }
        self.refresh_listas(true);
    }

    pub(crate) fn importar(&mut self) {
        if self.ponte.foco_ativo {
            mensagem(
                self.hwnd,
                "Modo Foco",
                "Desative o foco para importar perfil.",
            );
            return;
        }
        let Some(caminho) = dialogo_abrir_arquivo(self.hwnd) else {
            return;
        };
        let exportacoes = match self.ponte.validar_importacao_arquivo(&caminho) {
            Ok(exportacoes) => exportacoes,
            Err(erro) => {
                mensagem(self.hwnd, "Importar perfil", &erro);
                return;
            }
        };
        // Nome duplicado pergunta substituir ou guardar os dois,
        // perfil por perfil; cancelar no lote cancela tudo.
        let mut substituicoes: Vec<bool> = Vec::new();
        for exportacao in &exportacoes {
            let tipo = exportacao
                .get("tipo")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let nome = exportacao
                .get("nome")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let existe = if tipo == "foco" {
                self.ponte.nomes_perfis().iter().any(|n| n == nome)
            } else {
                self.ponte.nomes_prioridade().iter().any(|n| n == nome)
            };
            if !existe {
                substituicoes.push(false);
                continue;
            }
            match dialogo_botoes(
                self.hwnd,
                "Importar perfil",
                &format!(
                    "Já existe um perfil {tipo} chamado \"{nome}\". \
                     Substituir o atual ou guardar os dois?"
                ),
                &["Substituir", "Guardar os dois", "Cancelar tudo"],
            ) {
                Some(0) => substituicoes.push(true),
                Some(1) => substituicoes.push(false),
                _ => return,
            }
        }
        self.ponte.aplicar_importacao(&exportacoes, &substituicoes);
        self.prioridade_marcados = self.ponte.niveis_prioridade();
        self.reconstruir_todas();
        mensagem(self.hwnd, "Modo Foco", "Perfil importado.");
    }

    // ---- oferta de vínculo/jogo ----------------------------------

    pub(crate) fn perguntar_oferta(&mut self, oferta: Oferta) {
        self.modal_aberto = true;
        let perfis = self.ponte.nomes_perfis();
        let prioridades = self.ponte.nomes_prioridade();
        let resultado = dialogo_oferta(
            self.hwnd,
            &oferta,
            &perfis,
            &prioridades,
        );
        self.modal_aberto = false;
        if let Some((perfil, prioridade)) = resultado {
            let aceita = Oferta {
                aplicativo: oferta.aplicativo.clone(),
                perfil,
                prioridade,
                jogo: oferta.jogo,
            };
            // Confirmação do que vai fechar, igual ao botão grande.
            self.ponte.selecionar_perfil(&aceita.perfil);
            self.ponte.marcados.insert(aceita.aplicativo.clone());
            match self.ponte.o_que_vai_fechar() {
                Ok(nomes) if !nomes.is_empty() => {
                    let lista = nomes
                        .iter()
                        .take(25)
                        .map(|n| format!("- {n}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !perguntar_sim_nao(
                        self.hwnd,
                        "Ativar foco",
                        &format!(
                            "Fechar estes aplicativos?\n\n{lista}\n\n\
                             Quem tiver trabalho não salvo vai pedir para salvar antes."
                        ),
                    ) {
                        self.reconstruir_pagina(0);
                        return;
                    }
                }
                Ok(_) => {}
                Err(erro) => {
                    mensagem(self.hwnd, "Modo Foco", &erro);
                    return;
                }
            }
            match self.ponte.aceitar_oferta(&aceita) {
                Ok(()) => self.depois_alternar(),
                Err(erro) => mensagem(self.hwnd, "Modo Foco", &erro),
            }
        }
    }

    // ---- atualização ---------------------------------------------

    pub(crate) fn conferir_atualizacao(&mut self, abertura: bool) {
        self.atualizacao_abertura = abertura;
        self.ultima_conferencia = crate::ponte::agora_epoch();
        let (tx, rx) = std::sync::mpsc::channel();
        self.atualizacao_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(atualizacao::conferir());
        });
    }

    pub(crate) fn receber_atualizacao(&mut self, disponivel: AtualizacaoDisponivel) {
        if version_parts(&disponivel.versao) <= version_parts(VERSAO) {
            return;
        }
        if self.ponte.foco_ativo {
            return; // nunca rouba tela durante o foco
        }
        if !self.atualizacao_abertura
            && update_silenced(&self.ponte.config, &disponivel.versao)
        {
            return;
        }
        let botoes: &[&str] = if self.atualizacao_abertura {
            &["Sim, atualizar", "Agora não"]
        } else {
            &["Sim, atualizar", "Agora não", "Não perguntar mais desta versão"]
        };
        match dialogo_botoes(
            self.hwnd,
            "Atualização do Modo Foco",
            &format!(
                "Saiu a versão {}. Quer atualizar agora? Seus perfis e \
                 configurações ficam guardados.",
                disponivel.versao
            ),
            botoes,
        ) {
            Some(0) => self.aplicar_atualizacao(disponivel),
            Some(2) => self.ponte.silenciar_atualizacao(&disponivel.versao),
            _ => {}
        }
    }

    pub(crate) fn aplicar_atualizacao(&mut self, disponivel: AtualizacaoDisponivel) {
        if self.ponte.foco_ativo {
            mensagem(
                self.hwnd,
                "Modo Foco",
                "Desative o foco para atualizar.",
            );
            return;
        }
        self.ponte.atualizando = true;
        mensagem(
            self.hwnd,
            "Modo Foco",
            "Baixando a atualização. O Modo Foco fecha e reabre sozinho na versão nova.",
        );
        match atualizacao::baixar_e_trocar(&disponivel) {
            Ok(()) => {
                self.ponte.saiu = true;
                self.fechar_janela();
            }
            Err(erro) => {
                self.ponte.atualizando = false;
                mensagem(self.hwnd, "Atualização", &erro);
            }
        }
    }
}
