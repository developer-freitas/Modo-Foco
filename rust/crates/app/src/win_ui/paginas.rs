//! Layout das nove abas, na ordem e com os textos do Python v1.14.0.43.
//!
//! Cada aba vira uma lista de itens (retângulo + espécie) agrupados em
//! regiões de rolagem. Toda altura de texto é medida com a fonte real na
//! largura real (nada de chute): explicação abre para baixo, lista rola
//! sozinha, botão ATIVAR/DESATIVAR fica sempre visível no rodapé da aba
//! Foco. Aqui não mora regra: só se lê a ponte e o estado da interface.
//!
//! Regiões: a 0 é a página (rola quando o conteúdo passa da altura). As
//! demais são caixas internas (listas, registro, Ajuda): o viewport fica
//! em coordenadas da página e acompanha a rolagem dela; as da aba Foco
//! (topo e lista) são fixas na tela. Itens guardam coordenadas locais ao
//! viewport da sua região.

use super::janela::UiEstado;
use super::*;

/// Uma linha da lista da aba Prioridade: derivada da mesma foto da
/// aba Foco (`ponte::linhas_prioridade_de`), conhecidos e
/// identificados ao vivo juntos.
pub(crate) use crate::ponte::LinhaPrioridade;

/// Tudo que a página precisa desenhar, já lido da ponte.
pub(crate) struct DadosPagina<'a> {
    pub ponte: &'a EstadoPonte,
    pub foto: &'a crate::ponte::FotoLista,
    pub prioridade: &'a [LinhaPrioridade],
    pub cpu_linhas: &'a [String],
    pub valvula_registro: &'a [String],
    /// Texto atual de cada caixa de edição (a digitação mora no controle).
    pub campos: &'a std::collections::HashMap<CampoId, String>,
    /// Ativando agora (fechamento educado em andamento).
    pub ativando: bool,
}

impl DadosPagina<'_> {
    fn texto_campo(&self, id: CampoId) -> String {
        self.campos.get(&id).cloned().unwrap_or_default()
    }
}

pub(crate) struct Layout {
    pub itens: Vec<Item>,
    pub regioes: Vec<Regiao>,
    /// Caixas de texto nativas: posição local na região indicada.
    pub campos: Vec<(CampoId, RECT, usize)>,
}

pub(crate) const OPCOES_LIMITADOR: &[&str] = &["Meio núcleo", "Um núcleo", "Dois núcleos", "Personalizado"];
pub(crate) fn opcoes_ram() -> Vec<String> {
    let mut opcoes: Vec<String> = crate::exibicao::OPCOES_RAM.iter().map(|(n, _)| n.to_string()).collect();
    opcoes.push("Personalizado".to_string());
    opcoes
}

fn idx(chave: &str) -> u16 {
    TITULOS_EXPLICACOES
        .iter()
        .position(|(c, _)| *c == chave)
        .unwrap_or(0) as u16
}

pub(crate) fn titulo_explicacao(chave: u16) -> &'static str {
    TITULOS_EXPLICACOES
        .get(chave as usize)
        .map(|(_, t)| *t)
        .unwrap_or("")
}

fn texto_explicacao(chave: u16) -> &'static str {
    let nome = TITULOS_EXPLICACOES
        .get(chave as usize)
        .map(|(c, _)| *c)
        .unwrap_or("");
    EXPLICACOES
        .iter()
        .find(|(c, _)| *c == nome)
        .map(|(_, t)| *t)
        .unwrap_or("")
}

/// Rótulo da lista do Foco, igual ao Python:
/// `nome  -  editora  -  N MB  -  tipo  (k parte(s) aberta(s))`.
pub(crate) fn rotulo_foco(linha: &crate::ponte::LinhaAplicativo) -> String {
    crate::exibicao::rotulo_foco(&linha.nome, &linha.editora, linha.memoria_mb, linha.webview, linha.orfa, linha.janela, linha.partes)
}

/// Constrói o layout de uma aba na largura/altura dadas.
pub(crate) fn montar(
    tela: &mut Tela,
    escala: f32,
    aba: usize,
    largura: i32,
    altura: i32,
    dados: &DadosPagina,
    ui: &UiEstado,
) -> Layout {
    let mut pag = Pagina::nova(tela, escala, largura, altura, ui);
    match aba {
        0 => foco(&mut pag, dados, ui),
        1 => perfis(&mut pag, dados, ui),
        2 => conexoes(&mut pag, dados, ui),
        3 => prioridade(&mut pag, dados, ui),
        4 => limitador(&mut pag, dados, ui),
        5 => valvula(&mut pag, dados, ui),
        6 => configuracoes(&mut pag, dados, ui),
        7 => novidades(&mut pag, ui),
        _ => ajuda(&mut pag),
    }
    pag.finalizar(aba)
}

// ---- construtor -------------------------------------------------------

struct Pagina<'a> {
    tela: &'a mut Tela,
    escala: f32,
    largura: i32,
    altura: i32,
    itens: Vec<Item>,
    regioes: Vec<Regiao>,
    campos: Vec<(CampoId, RECT, usize)>,
    /// Margem esquerda do conteúdo (já com o respiro interno da aba).
    x: i32,
    /// Caneta vertical (coordenadas locais da região atual).
    y: i32,
    /// Largura útil para a direita a partir de `x`.
    largura_util: i32,
    regiao: usize,
}

impl<'a> Pagina<'a> {
    fn nova(tela: &'a mut Tela, escala: f32, largura: i32, altura: i32, _ui: &UiEstado) -> Pagina<'a> {
        let folga_rolagem = px(escala, 14);
        Pagina {
            tela,
            escala,
            largura,
            altura,
            itens: Vec::new(),
            regioes: vec![Regiao {
                id: RegiaoId::Pagina(0),
                viewport: retangulo(0, 0, largura, altura),
                altura,
                offset: 0,
                fixa: true,
            }],
            campos: Vec::new(),
            x: px(escala, 20),
            y: 0,
            largura_util: (largura - px(escala, 20) - folga_rolagem).max(1),
            regiao: 0,
        }
    }

    fn p(&self, v: i32) -> i32 {
        px(self.escala, v)
    }

    fn linha(&mut self, fonte: Fonte) -> i32 {
        self.tela.altura_linha(fonte)
    }

    fn add(&mut self, id: Id, ret: RECT, especie: Especie) {
        let regiao = self.regiao;
        self.itens.push(Item {
            id,
            regiao,
            ret,
            especie,
        });
    }

    /// Cria uma região nova e passa a desenhar dentro dela (coordenadas
    /// locais). Devolve o índice para voltar depois.
    fn entrar_regiao(&mut self, id: RegiaoId, viewport: RECT, altura: i32, fixa: bool) -> usize {
        let indice = self.regioes.len();
        self.regioes.push(Regiao {
            id,
            viewport,
            altura,
            offset: 0,
            fixa,
        });
        self.regiao = indice;
        indice
    }

    fn voltar_regiao(&mut self, indice: usize, x: i32, y: i32, largura_util: i32) {
        self.regiao = indice;
        self.x = x;
        self.y = y;
        self.largura_util = largura_util;
    }

    /// Texto solto que quebra linha; avança a caneta e devolve a altura.
    fn texto(&mut self, texto: &str, estilo: EstiloTexto, x: i32, largura: i32) -> i32 {
        let fonte = fonte_de(estilo);
        let altura = altura_rotulo(self.tela, fonte, texto, largura.max(1));
        let topo = self.y;
        self.add(
            Id::Nenhum,
            retangulo(x, topo, largura, altura),
            Especie::Texto {
                texto: texto.to_string(),
                estilo,
            },
        );
        self.y += altura;
        altura
    }

    /// Rótulo de uma linha em posição absoluta; devolve a largura.
    fn rotulo(&mut self, texto: &str, estilo: EstiloTexto, x: i32, y: i32) -> i32 {
        let fonte = fonte_de(estilo);
        let m = self.tela.medir(fonte, texto);
        self.add(
            Id::Nenhum,
            retangulo(x, y, m.cx, m.cy),
            Especie::Texto {
                texto: texto.to_string(),
                estilo,
            },
        );
        m.cx
    }

    /// Título 14 pt negrito da aba, com o respiro (12, 12) do Python.
    fn titulo(&mut self, texto: &str) {
        self.y += self.p(12);
        let altura = self.linha(Fonte::Titulo);
        let topo = self.y;
        self.add(
            Id::Nenhum,
            retangulo(self.x, topo, self.largura_util, altura),
            Especie::Texto {
                texto: texto.to_string(),
                estilo: EstiloTexto::Titulo,
            },
        );
        self.y += altura + self.p(12);
    }

    /// Rótulo de seção 11 pt negrito com padding (12, 16, 12, 4).
    fn secao(&mut self, texto: &str) {
        self.y += self.p(16);
        let altura = self.linha(Fonte::OnzeNegrito);
        let topo = self.y;
        self.add(
            Id::Nenhum,
            retangulo(self.x, topo, self.largura_util, altura),
            Especie::Texto {
                texto: texto.to_string(),
                estilo: EstiloTexto::Secao,
            },
        );
        self.y += altura + self.p(4);
    }

    /// Explicação com setinha: fechada só a setinha e o título; aberta,
    /// o texto desce embaixo, um pouco para dentro. `respiro` = (acima, abaixo).
    fn explicacao(&mut self, chave: u16, texto: &str, respiro: (i32, i32), ui: &UiEstado) {
        self.y += self.p(respiro.0);
        let aberta = ui.explicacoes_abertas.contains(&chave);
        let altura_titulo = self.linha(Fonte::DezNegrito).max(self.p(SETINHA + 8));
        let topo = self.y;
        self.add(
            Id::Explicacao(chave),
            retangulo(self.x, topo, self.largura_util, altura_titulo),
            Especie::Seta {
                titulo: titulo_explicacao(chave).to_string(),
                aberta,
                estilo_titulo: EstiloTexto::TituloExplicacao,
                sem_titulo: false,
            },
        );
        self.y += altura_titulo;
        if aberta {
            let x_corpo = self.x + self.p(18);
            self.texto(texto, EstiloTexto::Nota, x_corpo, self.largura_util - self.p(18));
            self.y += self.p(6);
        }
        self.y += self.p(respiro.1);
    }

    /// Assunto com setinha (Novidades), com fonte/título próprios.
    fn assunto(&mut self, chave: u16, titulo: &str, texto: Option<&str>, estilo: EstiloTexto, respiro: (i32, i32), ui: &UiEstado) {
        self.y += self.p(respiro.0);
        let aberta = ui.explicacoes_abertas.contains(&chave);
        let altura_titulo = self.linha(fonte_de(estilo)).max(self.p(SETINHA + 8));
        let topo = self.y;
        self.add(
            Id::Explicacao(chave),
            retangulo(self.x, topo, self.largura_util, altura_titulo),
            Especie::Seta {
                titulo: titulo.to_string(),
                aberta,
                estilo_titulo: estilo,
                sem_titulo: false,
            },
        );
        self.y += altura_titulo;
        if aberta {
            if let Some(texto) = texto {
                let x_corpo = self.x + self.p(18);
                self.texto(texto, EstiloTexto::Nota, x_corpo, self.largura_util - self.p(18));
                self.y += self.p(4);
            }
        }
        self.y += self.p(respiro.1);
    }

    /// Caixinha com rótulo; `respiro` = (acima, abaixo) como no Python.
    fn caixa(&mut self, id: Id, texto: &str, marcado: bool, travado: bool, respiro: (i32, i32)) {
        self.y += self.p(respiro.0);
        let lado = self.p(CAIXINHA);
        let altura_rotulo = altura_rotulo(self.tela, Fonte::Dez, texto, (self.largura_util - lado - self.p(8)).max(1));
        let altura = altura_rotulo.max(lado);
        let topo = self.y;
        self.add(
            id,
            retangulo(self.x, topo, self.largura_util, altura),
            Especie::Caixa {
                texto: texto.to_string(),
                marcado,
                travado,
                so_caixa: false,
            },
        );
        self.y = topo + altura + self.p(respiro.1);
    }

    /// Botão isolado alinhado à esquerda.
    fn botao(&mut self, id: Id, texto: &str, estilo: EstiloBotao, respiro: (i32, i32), habilitado: bool) {
        self.y += self.p(respiro.0);
        let largura = largura_botao_estilo(self.tela, self.escala, texto, estilo).min(self.largura_util.max(1));
        let topo = self.y;
        self.add(
            id,
            retangulo(self.x, topo, largura, self.p(BOTAO_ALTURA)),
            Especie::Botao {
                texto: texto.to_string(),
                estilo,
                habilitado,
            },
        );
        self.y = topo + self.p(BOTAO_ALTURA) + self.p(respiro.1);
    }

    /// Linha de peças da esquerda para a direita com quebra automática:
    /// o que não cabe desce inteiro para a linha de baixo (nada é cortado).
    fn linha_de(&mut self, respiro_topo: i32, pecas: Vec<Peca>) {
        self.y += self.p(respiro_topo);
        let x_ini = self.x;
        let limite = self.x + self.largura_util;
        let mut x = x_ini;
        let mut y_linha = self.y;
        let mut altura_linha = 0;
        let mut na_linha: Vec<(Peca, RECT)> = Vec::new();
        let mut proxima: Vec<Peca> = Vec::new();
        let mut pecas = pecas.into_iter().peekable();
        while let Some(peca) = pecas.next() {
            let (largura, altura) = self.medir_peca(&peca);
            // Peça maior que a linha inteira encolhe para a
            // largura útil (rótulo/combo recorta), nunca vaza.
            let largura = largura.min(self.largura_util.max(1));
            if !na_linha.is_empty() && x + largura > limite {
                // Fecha a linha atual com a altura final e desce.
                let altura_final = altura_linha.max(altura);
                for (p, r) in na_linha.drain(..) {
                    let r = RECT {
                        top: y_linha + (altura_final - altura_ret(r)) / 2,
                        ..r
                    };
                    self.colocar(p, r);
                }
                self.y = y_linha + altura_final + self.p(4);
                y_linha = self.y;
                x = x_ini;
                altura_linha = 0;
            }
            let r = retangulo(x, y_linha, largura, altura);
            na_linha.push((peca, r));
            altura_linha = altura_linha.max(altura);
            x += largura + self.p(6);
            proxima.clear();
        }
        for (p, r) in na_linha {
            let r = RECT {
                top: y_linha + (altura_linha - altura_ret(r)) / 2,
                ..r
            };
            self.colocar(p, r);
        }
        self.y = y_linha + altura_linha;
    }

    fn medir_peca(&mut self, peca: &Peca) -> (i32, i32) {
        match peca {
            Peca::Rotulo(t, _) => {
                let m = self.tela.medir(Fonte::Dez, t);
                (m.cx, m.cy)
            }
            Peca::Botao { texto, estilo, .. } => (
                largura_botao_estilo(self.tela, self.escala, texto, *estilo),
                self.p(BOTAO_ALTURA),
            ),
            Peca::Combo { texto, min_chars, .. } => (
                largura_combo(self.tela, self.escala, texto, min_chars * 7 + 20),
                self.p(COMBO_ALTURA),
            ),
            Peca::Campo { largura, .. } => (self.p(*largura), self.p(CAMPO_ALTURA)),
            Peca::Espaco(v) => (self.p(*v), 0),
        }
    }

    fn colocar(&mut self, peca: Peca, r: RECT) {
        match peca {
            Peca::Rotulo(t, estilo) => {
                self.rotulo(&t, estilo, r.left, r.top);
            }
            Peca::Botao { id, texto, estilo, habilitado } => {
                self.add(id, r, Especie::Botao {
                    texto,
                    estilo,
                    habilitado,
                });
            }
            Peca::Combo { id, texto, habilitado, .. } => {
                self.add(id, r, Especie::Combo { texto, habilitado });
            }
            Peca::Campo { id, .. } => {
                self.campos.push((id, r, self.regiao));
            }
            Peca::Espaco(_) => {}
        }
    }

    /// Caixa de texto rolável (registro, listas, Ajuda): moldura na
    /// região atual + região interna com uma linha por parágrafo.
    fn caixa_texto(&mut self, id: RegiaoId, linhas: &[String], fonte: Fonte, altura_visivel: i32, respiro: (i32, i32), pad: (i32, i32)) {
        self.y += self.p(respiro.0);
        let moldura = retangulo(self.x, self.y, self.largura_util, altura_visivel);
        self.add(Id::Nenhum, moldura, Especie::Moldura);
        let interno = RECT {
            left: moldura.left + self.p(pad.0),
            top: moldura.top + self.p(pad.1),
            right: moldura.right - self.p(pad.0 + 10),
            bottom: moldura.bottom - self.p(pad.1),
        };
        let (x_volta, y_volta, l_volta) = (self.x, self.y, self.largura_util);
        self.entrar_regiao(id, interno, altura_ret(interno), false);
        self.x = 0;
        self.y = 0;
        self.largura_util = largura_ret(interno);
        let mut primeiro = true;
        for linha in linhas {
            if !primeiro {
                self.y += self.p(2);
            }
            primeiro = false;
            if linha.is_empty() {
                self.y += self.linha(fonte);
            } else {
                self.texto(linha, if matches!(fonte, Fonte::Mono9 | Fonte::Mono10) { EstiloTexto::Mono } else { EstiloTexto::Ajuda }, 0, self.largura_util);
            }
        }
        let altura_conteudo = self.y.max(altura_ret(interno));
        let indice = self.regiao;
        self.regioes[indice].altura = altura_conteudo;
        self.voltar_regiao(0, x_volta, y_volta, l_volta);
        self.y = moldura.bottom + self.p(respiro.1);
    }

    fn finalizar(mut self, aba: usize) -> Layout {
        if let Some(r) = self.regioes.first_mut() {
            r.id = RegiaoId::Pagina(aba);
            r.altura = self.y.max(self.altura);
        }
        Layout {
            itens: self.itens,
            regioes: self.regioes,
            campos: self.campos,
        }
    }
}

enum Peca {
    Rotulo(String, EstiloTexto),
    Botao { id: Id, texto: String, estilo: EstiloBotao, habilitado: bool },
    Combo { id: Id, texto: String, min_chars: i32, habilitado: bool },
    Campo { id: CampoId, largura: i32 },
    Espaco(i32),
}

fn botao(id: Id, texto: &str, estilo: EstiloBotao) -> Peca {
    Peca::Botao {
        id,
        texto: texto.to_string(),
        estilo,
        habilitado: true,
    }
}

fn rotulo(texto: &str) -> Peca {
    Peca::Rotulo(texto.to_string(), EstiloTexto::Corpo)
}

fn rotulo_nota(texto: &str) -> Peca {
    Peca::Rotulo(texto.to_string(), EstiloTexto::Nota)
}

fn combo(id: Id, texto: String, min_chars: i32) -> Peca {
    Peca::Combo {
        id,
        texto,
        min_chars,
        habilitado: true,
    }
}

fn campo(id: CampoId, largura: i32) -> Peca {
    Peca::Campo { id, largura }
}

// ---- aba Foco -----------------------------------------------------------

fn foco(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    let altura = pag.altura;
    let largura = pag.largura;

    // Medidas do bloco fixo (botão + estado + registro) para reservar o
    // rodapé: ele nunca é cortado, mesmo em 520x560.
    let linha_registro = pag.linha(Fonte::Mono9);
    let linhas_registro = if altura < px(escala, 520) { 2 } else { 4 };
    let altura_registro = linha_registro * linhas_registro + px(escala, 12);
    let altura_estado = altura_rotulo(pag.tela, Fonte::Doze, &texto_status(dados), largura - px(escala, 24)) + px(escala, 6);
    let altura_botao = px(escala, 46) + px(escala, 20);

    // --- rodapé fixo (região 0, coordenadas da página) ---
    let x_rodape = px(escala, 10);
    let largura_rodape = largura - px(escala, 20);
    let mut y = altura - px(escala, 10) - altura_registro;
    // registro (5 linhas, Consolas 9) com rolagem própria pelo fim
    let registro: Vec<String> = ponte.registro.iter().cloned().collect();
    let linhas = if registro.is_empty() {
        vec![String::new(); 5]
    } else {
        registro
    };
    let moldura = retangulo(x_rodape, y, largura_rodape, altura_registro);
    pag.add(Id::Nenhum, moldura, Especie::Moldura);
    {
        let interno = RECT {
            left: moldura.left + px(escala, 8),
            top: moldura.top + px(escala, 6),
            right: moldura.right - px(escala, 18),
            bottom: moldura.bottom - px(escala, 6),
        };
        pag.entrar_regiao(RegiaoId::Caixa(1), interno, altura_ret(interno), true);
        pag.x = 0;
        pag.y = 0;
        pag.largura_util = largura_ret(interno);
        for linha in &linhas {
            pag.texto(linha, EstiloTexto::Registro, 0, pag.largura_util);
        }
        let indice = pag.regiao;
        pag.regioes[indice].id = RegiaoId::Registro;
        pag.regioes[indice].altura = pag.y.max(altura_ret(interno));
        pag.voltar_regiao(0, x_rodape, y, largura_rodape);
    }
    y -= altura_estado;
    let texto_estado = texto_status(dados);
    {
        let topo = y + px(escala, 2);
        let altura = altura_rotulo(pag.tela, Fonte::Doze, &texto_estado, largura_rodape - px(escala, 4));
        pag.add(
            Id::Nenhum,
            retangulo(x_rodape + px(escala, 2), topo, largura_rodape - px(escala, 4), altura),
            Especie::Texto {
                texto: texto_estado,
                estilo: EstiloTexto::Estado,
            },
        );
    }
    y -= altura_botao;
    pag.add(
        Id::ToggleFoco,
        retangulo(x_rodape, y + px(escala, 10), largura_rodape, px(escala, 46)),
        Especie::Botao {
            texto: if ponte.foco_ativo { "DESATIVAR FOCO".to_string() } else { "ATIVAR FOCO".to_string() },
            estilo: EstiloBotao::Grande(if ponte.foco_ativo { Grande::Desativar } else { Grande::Ativar }),
            habilitado: !ponte.atualizando && !dados.ativando,
        },
    );
    let resto = (y - px(escala, 4)).max(px(escala, 120));

    // --- topo rolável (fixo na tela): perfil, compartilhar, vínculo, explicações ---
    let x_topo = px(escala, 20);
    let largura_topo = largura - x_topo - px(escala, 14);
    let indice_topo = pag.entrar_regiao(RegiaoId::TopoFoco, retangulo(0, 0, largura, 0), 0, true);
    pag.x = x_topo;
    pag.y = px(escala, 10);
    pag.largura_util = largura_topo;

    let nomes = ponte.nomes_perfis();
    let mapa = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_FOCO);
    let exibido_atual = mapa
        .iter()
        .find(|(_, completo)| **completo == ponte.perfil_atual)
        .map(|(e, _)| e.clone())
        .unwrap_or_else(|| ponte.perfil_atual.clone());
    pag.linha_de(0, vec![
        rotulo("Perfil:"),
        combo(Id::PerfilFoco, exibido_atual, 36),
        botao(Id::NovoPerfil, "Novo perfil", EstiloBotao::Secundario),
        botao(Id::DuplicarPerfil, "Duplicar perfil", EstiloBotao::Secundario),
        botao(Id::ExcluirPerfil, "Excluir perfil", EstiloBotao::Secundario),
    ]);
    pag.texto("Marcação salva sozinha neste perfil.", EstiloTexto::Nota, pag.x, pag.largura_util);
    pag.y += px(escala, 2);

    pag.explicacao(idx("foco_pode_rodar"), texto_explicacao(idx("foco_pode_rodar")), (0, 0), ui);
    // Pesquisa na lista de processos (pedido de Josué em 2026-12-31):
    // mesmo campo do "Quando abrir:", filtrando a lista pelo nome
    // digitado a cada letra, sem mexer em marcação nem prateleira.
    let pesquisa_topo = modo_foco_core::display::normalizar_pesquisa(&dados.texto_campo(CampoId::PesquisaProcessos));
    let total_linhas = dados.foto.linhas.len();
    let visiveis = dados
        .foto
        .linhas
        .iter()
        .filter(|linha| linha_combina_pesquisa(linha, &pesquisa_topo))
        .count();
    let rotulo_ordenacao = rotulo_ordenacao(ui.ordenacao_processos);
    pag.linha_de(6, vec![
        rotulo("Pesquisar:"),
        campo(CampoId::PesquisaProcessos, 200),
        botao(Id::LimparPesquisa, "Limpar", EstiloBotao::Secundario),
        rotulo_nota(&format!("{visiveis} de {total_linhas}")),
        rotulo("Ordenar:"),
        combo(Id::OrdenarProcessos, rotulo_ordenacao.to_string(), 20),
    ]);
    // Registro da última ativação + configurações da época.
    let (texto_registro, tem_registro) = match &ponte.ultima_ativacao {
        Some(ultima) => {
            let quando = ultima.get("quando").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let perfil = ultima.get("perfil").and_then(|v| v.as_str()).unwrap_or("");
            (
                format!(
                    "Registro da ativação: {} · perfil \"{}\"",
                    crate::ponte::data_hora_local(quando),
                    perfil
                ),
                true,
            )
        }
        None => ("Registro da ativação: nenhuma ainda.".to_string(), false),
    };
    pag.linha_de(6, vec![
        rotulo_nota(&texto_registro),
        Peca::Botao {
            id: Id::RegistroAtivacaoConfig,
            texto: "Configurações".to_string(),
            estilo: EstiloBotao::Secundario,
            habilitado: tem_registro,
        },
    ]);
    pag.y += px(escala, 6);
    let altura_topo_natural = pag.y;

    // --- lista (fixa na tela, rolagem própria) ---
    // Topo com teto: em janela baixa ele rola por dentro e a
    // lista guarda altura mínima; rodapé e ATIVAR nunca ficam
    // cobertos pelo topo.
    let altura_topo_visivel = modo_foco_win::puro_ui::altura_topo_foco_visivel(
        altura_topo_natural,
        resto,
        px(escala, 80),
    );
    let altura_lista = (resto - altura_topo_visivel).max(0);
    let (x_lista, largura_lista) = (px(escala, 10), largura - px(escala, 20));
    let viewport_lista = retangulo(x_lista, altura_topo_visivel, largura_lista, altura_lista);
    pag.entrar_regiao(RegiaoId::ListaFoco, viewport_lista, 0, true);
    pag.regioes[indice_topo].viewport = retangulo(0, 0, largura, altura_topo_visivel);
    pag.regioes[indice_topo].altura = altura_topo_natural;
    pag.x = px(escala, 10);
    pag.y = px(escala, 4);
    pag.largura_util = largura_lista - px(escala, 20);
    pag.add(
        Id::Nenhum,
        retangulo(0, 0, largura_lista, altura_lista),
        Especie::Moldura,
    );
    let linha_lista = pag.linha(Fonte::Dez).max(px(escala, 20));
    let pesquisa = modo_foco_core::display::normalizar_pesquisa(&dados.texto_campo(CampoId::PesquisaProcessos));
    let mut mostrou_algum = false;
    let mut prateleira_atual: Option<u8> = None;
    // Ordenação só de exibição, dentro de cada prateleira: clicar de
    // novo no mesmo botão volta à ordem padrão.
    let mut linhas_ordenadas: Vec<&crate::ponte::LinhaAplicativo> = dados.foto.linhas.iter().collect();
    match ui.ordenacao_processos {
        1 => linhas_ordenadas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(modo_foco_core::display::normalizar_pesquisa(&a.nome).cmp(&modo_foco_core::display::normalizar_pesquisa(&b.nome)))
        }),
        2 => linhas_ordenadas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(modo_foco_core::display::normalizar_pesquisa(&b.nome).cmp(&modo_foco_core::display::normalizar_pesquisa(&a.nome)))
        }),
        3 => linhas_ordenadas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(b.memoria_mb.partial_cmp(&a.memoria_mb).unwrap_or(std::cmp::Ordering::Equal))
        }),
        4 => linhas_ordenadas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(a.memoria_mb.partial_cmp(&b.memoria_mb).unwrap_or(std::cmp::Ordering::Equal))
        }),
        _ => {}
    }
    for linha in linhas_ordenadas {
        if !linha_combina_pesquisa(linha, &pesquisa) {
            continue;
        }
        mostrou_algum = true;
        if prateleira_atual != Some(linha.prateleira) {
            prateleira_atual = Some(linha.prateleira);
            let titulo = if linha.prateleira == 0 {
                "Conhecidos — marque o que pode rodar"
            } else {
                "Desconhecidos — marque o que quer fechar"
            };
            pag.texto(titulo, EstiloTexto::Nota, pag.x + px(escala, 4), pag.largura_util);
            pag.y += px(escala, 2);
            if linha.prateleira != 0 {
                pag.texto(
                    "Não sei o que são nem se são seguros. Marque só o que você conhece.",
                    EstiloTexto::Nota,
                    pag.x + px(escala, 4),
                    pag.largura_util,
                );
                pag.y += px(escala, 2);
            }
        }
        let topo = pag.y;
        let tem_filhos = !linha.filhos.is_empty();
        let x_seta = pag.x;
        let x_caixa = if tem_filhos { pag.x + px(escala, 22) } else { pag.x + px(escala, 22) };
        if tem_filhos {
            pag.add(
                Id::FocoSeta(linha.lower.clone()),
                retangulo(x_seta, topo, px(escala, 18), linha_lista),
                Especie::Seta {
                    // Nome da setinha (tooltip no mouse por cima):
                    // sem título desenhado, o texto é o nome dela.
                    titulo: if ui.filhos_abertos.contains(&linha.lower) {
                        format!("Esconder ajudantes de {}", linha.nome)
                    } else {
                        format!("Mostrar ajudantes de {}", linha.nome)
                    },
                    aberta: ui.filhos_abertos.contains(&linha.lower),
                    estilo_titulo: EstiloTexto::Corpo,
                    sem_titulo: true,
                },
            );
        }
        let mut rotulo = if linha.selo.is_empty() {
            rotulo_foco(linha)
        } else {
            format!("{}  -  {}", rotulo_foco(linha), linha.selo)
        };
        if linha.travado {
            // Ajudante de aplicativo marcado: fica rodando junto com
            // ele. Escrito na linha, sem caixinha opaca sem motivo;
            // clicar marca o ajudante também.
            rotulo.push_str("  -  ajudante de aplicativo marcado; fica aberto junto (clique para marcar também)");
        }
        let altura_rotulo = altura_rotulo(pag.tela, Fonte::Dez, &rotulo, (pag.largura_util - px(escala, 46)).max(1));
        let altura = altura_rotulo.max(linha_lista);
        pag.add(
            Id::FocoCaixa(linha.lower.clone()),
            retangulo(x_caixa, topo, pag.largura_util - px(escala, 22), altura),
            Especie::Caixa {
                texto: rotulo,
                marcado: linha.marcado,
                travado: linha.travado,
                so_caixa: false,
            },
        );
        pag.y += altura + px(escala, 2);
        if tem_filhos && ui.filhos_abertos.contains(&linha.lower) {
            for filho in &linha.filhos {
                let x_filho = pag.x + px(escala, 38);
                pag.texto(filho.trim_start_matches('↳').trim(), EstiloTexto::Filho, x_filho, pag.largura_util - px(escala, 38));
            }
        }
    }
    if !pesquisa.is_empty() && !mostrou_algum {
        pag.texto("Nenhum aplicativo com esse nome. Limpe a pesquisa para ver todos.", EstiloTexto::Nota, pag.x + px(escala, 4), pag.largura_util);
    }
    let indice_lista = pag.regiao;
    pag.regioes[indice_lista].altura = pag.y.max(altura_lista);
    pag.voltar_regiao(0, x_rodape, altura, largura_rodape);
}


/// Linha combina com a pesquisa (já normalizada): mesma regra da
/// Prioridade, editora incluída (regra única na ponte).
fn linha_combina_pesquisa(linha: &crate::ponte::LinhaAplicativo, pesquisa: &str) -> bool {
    linha.combina_pesquisa(pesquisa)
}

/// Rótulo da ordenação das listas (Foco e Prioridade, um só).
fn rotulo_ordenacao(ordenacao: u8) -> &'static str {
    match ordenacao {
        1 => "Nome (A-Z)",
        2 => "Nome (Z-A)",
        3 => "RAM (maior primeiro)",
        4 => "RAM (menor primeiro)",
        _ => "Padrão",
    }
}

/// Rodapé da lista: quantos podem fechar, soma e o que ativar libera.
fn texto_status(dados: &DadosPagina) -> String {
    let foto = dados.foto;
    let base = crate::exibicao::texto_status(foto.linhas.len(), foto.total_mb, foto.livre_mb, foto.oculto_mb);
    if foto.desempenho.is_empty() {
        base
    } else {
        format!("{base}  -  {}", foto.desempenho)
    }
}

// ---- aba Prioridade -----------------------------------------------------

fn prioridade(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 20);
    pag.explicacao(idx("prioridade_aplicativos"), texto_explicacao(idx("prioridade_aplicativos")), (10, 10), ui);

    let nomes = ponte.nomes_prioridade();
    let mapa = mapa_exibicao(&nomes, NOME_PERFIL_LIMITE_PRIORIDADE);
    let exibido = mapa
        .iter()
        .find(|(_, completo)| **completo == ponte.prioridade_selecionada())
        .map(|(e, _)| e.clone())
        .unwrap_or_else(|| ponte.prioridade_selecionada());
    pag.linha_de(0, vec![
        rotulo("Perfil de prioridade:"),
        combo(Id::PrioridadePerfil, exibido, 27),
        botao(Id::NovaPrioridade, "Novo perfil", EstiloBotao::Secundario),
        botao(Id::ExcluirPrioridade, "Excluir perfil", EstiloBotao::Secundario),
    ]);
    pag.y += px(escala, 4);
    pag.texto("Marcação e nível salvos sozinhos neste perfil.", EstiloTexto::Nota, pag.x, pag.largura_util);
    pag.explicacao(idx("prioridade_perfis_ligados"), texto_explicacao(idx("prioridade_perfis_ligados")), (8, 0), ui);

    // Ligações: uma caixinha por perfil de foco (nome cortado em 30).
    let ligados = ponte.ligacoes_prioridade();
    let perfis = ponte.nomes_perfis();
    let linha_ligacao = pag.linha(Fonte::Dez).max(pag.p(CAIXINHA));
    let x_ini = pag.x + pag.p(6);
    let limite = pag.x + pag.largura_util;
    let mut x = x_ini;
    let mut y = pag.y + pag.p(2);
    for perfil in &perfis {
        let texto = nome_exibicao(perfil, NOME_PERFIL_LIMITE_VINCULO);
        let w = pag.p(CAIXINHA + 8) + pag.tela.medir(Fonte::Dez, &texto).cx;
        if x > x_ini && x + w > limite {
            x = x_ini;
            y += linha_ligacao + pag.p(2);
        }
        pag.add(
            Id::Ligacao(perfil.clone()),
            retangulo(x, y, w, linha_ligacao),
            Especie::Ligacao {
                texto,
                marcado: ligados.iter().any(|l| l == perfil),
            },
        );
        x += w + pag.p(6);
    }
    pag.y = y + linha_ligacao + pag.p(2);

    pag.linha_de(6, vec![botao(Id::AplicarPrioridade, "Aplicar agora aos marcados", EstiloBotao::Primario)]);
    pag.y += pag.p(10);

    // Mesma pesquisa e ordenação da aba Foco (pedido de Josué em
    // 2026-12-31): filtrar não mexe em marcação nem nível.
    let pesquisa_prio = modo_foco_core::display::normalizar_pesquisa(&dados.texto_campo(CampoId::PesquisaPrioridade));
    // Mesma pesquisa do Foco, caminho incluído: "assetto" acha o
    // jogo pelo nome e pela pasta (etapas 14 e 15).
    let combina_prio = |linha: &LinhaPrioridade| linha.combina_pesquisa(&pesquisa_prio);
    let visiveis_prio = dados.prioridade.iter().filter(|l| combina_prio(l)).count();
    let rotulo_ordenacao_prio = rotulo_ordenacao(ui.ordenacao_prioridade);
    pag.linha_de(0, vec![
        rotulo("Pesquisar:"),
        campo(CampoId::PesquisaPrioridade, 200),
        botao(Id::LimparPesquisaPrioridade, "Limpar", EstiloBotao::Secundario),
        rotulo_nota(&format!("{visiveis_prio} de {}", dados.prioridade.len())),
        rotulo("Ordenar:"),
        combo(Id::OrdenarPrioridade, rotulo_ordenacao_prio.to_string(), 20),
    ]);
    pag.y += pag.p(6);

    // Lista: os mesmos aplicativos da aba Foco (conhecidos e
    // identificados ao vivo), mais a escolha do nível; altura
    // restante da página, no mínimo 120.
    let altura_lista = (pag.altura - pag.y - px(escala, 10)).max(px(escala, 56));
    let viewport = retangulo(px(escala, 10), pag.y, pag.largura - px(escala, 20), altura_lista);
    pag.add(Id::Nenhum, viewport, Especie::Moldura);
    let interno = RECT {
        left: viewport.left + px(escala, 8),
        top: viewport.top + px(escala, 4),
        right: viewport.right - px(escala, 16),
        bottom: viewport.bottom - px(escala, 4),
    };
    let (x_v, l_v) = (pag.x, pag.largura_util);
    pag.entrar_regiao(RegiaoId::ListaPrioridade, interno, altura_ret(interno), false);
    pag.x = 0;
    pag.y = 0;
    pag.largura_util = largura_ret(interno);
    let largura_nivel = chars(escala, 18);
    let mut linhas: Vec<&LinhaPrioridade> = dados.prioridade.iter().filter(|l| combina_prio(l)).collect();
    // Mesma ordem do Foco: padrão é a ordem da foto (conhecidos,
    // depois identificados); ordenar mexe só dentro da prateleira.
    match ui.ordenacao_prioridade {
        1 => linhas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(modo_foco_core::display::normalizar_pesquisa(&a.nome).cmp(&modo_foco_core::display::normalizar_pesquisa(&b.nome)))
        }),
        2 => linhas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(modo_foco_core::display::normalizar_pesquisa(&b.nome).cmp(&modo_foco_core::display::normalizar_pesquisa(&a.nome)))
        }),
        3 => linhas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(b.memoria_mb.partial_cmp(&a.memoria_mb).unwrap_or(std::cmp::Ordering::Equal))
        }),
        4 => linhas.sort_by(|a, b| {
            a.prateleira.cmp(&b.prateleira)
                .then(a.memoria_mb.partial_cmp(&b.memoria_mb).unwrap_or(std::cmp::Ordering::Equal))
        }),
        _ => {}
    }
    if linhas.is_empty() && !pesquisa_prio.is_empty() {
        pag.texto("Nenhum aplicativo com esse nome. Limpe a pesquisa para ver todos.", EstiloTexto::Nota, px(escala, 4), pag.largura_util);
    }
    let linha_lista = pag.linha(Fonte::Dez).max(px(escala, 30));
    for linha in linhas {
        let editora = if linha.editora.is_empty() {
            String::new()
        } else {
            format!("  -  {}", linha.editora)
        };
        // Identificado ao vivo mostra nome de verdade e executável
        // ("Assetto Corsa (acs.exe)"), com o mesmo selo do Foco.
        let executavel = if linha.prateleira == 1 && linha.nome != linha.lower {
            format!(" ({})", linha.lower)
        } else {
            String::new()
        };
        let selo = if linha.selo.is_empty() {
            String::new()
        } else {
            format!("  -  {}", linha.selo)
        };
        let texto = format!(
            "{}{}{}  -  {}  -  {}{}",
            linha.nome,
            executavel,
            editora,
            mb(linha.memoria_mb),
            crate::ponte::plural(linha.partes, "parte", "partes"),
            selo
        );
        // Combo do nível sempre rotulado: "Nível:" ao lado dele.
        let largura_rotulo_nivel = pag.tela.medir(Fonte::Dez, "Nível:").cx + px(escala, 6);
        let largura_rotulo =
            pag.largura_util - largura_nivel - largura_rotulo_nivel - px(escala, 8);
        let altura_rotulo = altura_rotulo(pag.tela, Fonte::Dez, &texto, (largura_rotulo - px(escala, 24)).max(1));
        let altura = altura_rotulo.max(linha_lista);
        let topo = pag.y;
        pag.add(
            Id::PrioCaixa(linha.lower.clone()),
            retangulo(0, topo, largura_rotulo, altura),
            Especie::Caixa {
                texto,
                marcado: ui.prioridade_marcados.get(&linha.lower).copied().unwrap_or(false),
                travado: false,
                so_caixa: false,
            },
        );
        let nivel = ui
            .prioridade_niveis
            .get(&linha.lower)
            .cloned()
            .unwrap_or_else(|| "Alta".to_string());
        let altura_linha = pag.linha(Fonte::Dez);
        pag.rotulo(
            "Nível:",
            EstiloTexto::Corpo,
            pag.largura_util - largura_nivel - largura_rotulo_nivel,
            topo + (altura - altura_linha) / 2,
        );
        pag.add(
            Id::PrioNivel(linha.lower.clone()),
            retangulo(pag.largura_util - largura_nivel, topo + (altura - px(escala, COMBO_ALTURA)) / 2, largura_nivel, px(escala, COMBO_ALTURA)),
            Especie::Combo {
                texto: nivel,
                habilitado: true,
            },
        );
        pag.y += altura + px(escala, 2);
    }
    let indice = pag.regiao;
    pag.regioes[indice].altura = pag.y.max(altura_ret(interno));
    pag.voltar_regiao(0, x_v, viewport.bottom + px(escala, 10), l_v);
}

fn chars(escala: f32, n: i32) -> i32 {
    px(escala, n * 7 + 20)
}

// ---- aba Limitador de CPU ----------------------------------------------

fn limitador(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.titulo("Limitador de CPU");
    pag.explicacao(idx("cpu_como_trabalha"), texto_explicacao(idx("cpu_como_trabalha")), (0, 0), ui);
    pag.caixa(Id::LimitadorLigado, "Ligar o limitador de CPU durante o foco", ponte.limitador_ligado(), false, (14, 2));
    pag.explicacao(idx("cpu_desligado_padrao"), texto_explicacao(idx("cpu_desligado_padrao")), (0, 0), ui);

    let (opcao, teto, personalizado) = ponte.teto_limitador();
    let mut pecas = vec![
        rotulo("Limite por aplicativo:"),
        combo(Id::LimitadorOpcao, opcao.clone(), 16),
    ];
    if opcao == "Personalizado" {
        pecas.push(campo(CampoId::CpuPersonalizado, 56));
        pecas.push(rotulo_nota("% da CPU inteira"));
    }
    pag.linha_de(14, pecas);
    pag.explicacao(idx("cpu_limite_aplicativo"), texto_explicacao(idx("cpu_limite_aplicativo")), (2, 0), ui);

    let fisicos = modo_foco_win::nucleos_fisicos().unwrap_or(0);
    let logicos = modo_foco_win::nucleos_logicos().unwrap_or(0);
    let texto_personalizado = dados.texto_campo(CampoId::CpuPersonalizado);
    // Etapa 20: o número mostrado é o teto real da opção
    // escolhida (antes, preset qualquer mostrava "um núcleo"),
    // em % da CPU inteira, igual ao Gerenciador de Tarefas.
    let percent = if opcao == "Personalizado" {
        parse_percent(&texto_personalizado, personalizado)
    } else {
        teto
    };
    let texto_maquina = texto_teto_percent(percent, fisicos, logicos);
    if opcao == "Personalizado" {
        // Faixa visível sem abrir explicação nenhuma.
        pag.y += px(escala, 2);
        pag.texto(
            "Escreva de 0,1 a 100 (% da CPU inteira), com vírgula ou ponto.",
            EstiloTexto::Nota,
            pag.x,
            pag.largura_util,
        );
    }
    pag.explicacao(idx("cpu_quanto_nesta_maquina"), &texto_maquina, (0, 0), ui);
    pag.explicacao(idx("cpu_ajuste_media"), &texto_compensacao_teto(percent), (0, 0), ui);

    pag.linha_de(10, vec![
        rotulo("Esperar antes de limitar:"),
        campo(CampoId::CpuEspera, 44),
        Peca::Espaco(0),
    ]);
    // Setas do spin logo depois do campo (depois do rotulo + campo).
    let topo_spin = pag.y - px(escala, BOTAO_ALTURA);
    let x_spin = pag.x + pag.tela.medir(Fonte::Dez, "Esperar antes de limitar:").cx + px(escala, 6) + px(escala, 44) + px(escala, 6);
    pag.add(Id::CpuEsperaMais, retangulo(x_spin, topo_spin + px(escala, 1), px(escala, 20), px(escala, 14)), Especie::BotaoSpin { para_cima: true });
    pag.add(Id::CpuEsperaMenos, retangulo(x_spin, topo_spin + px(escala, 15), px(escala, 20), px(escala, 14)), Especie::BotaoSpin { para_cima: false });
    pag.y -= pag.linha(Fonte::Dez) * 0;
    // "segundos" na mesma linha, depois das setas.
    let topo_linha = pag.y - px(escala, BOTAO_ALTURA);
    let altura_dez = pag.linha(Fonte::Dez);
    let x_segundos = x_spin + px(escala, 26);
    pag.rotulo("segundos", EstiloTexto::Nota, x_segundos, topo_linha + (px(escala, BOTAO_ALTURA) - altura_dez) / 2);
    pag.explicacao(idx("cpu_esperar"), texto_explicacao(idx("cpu_esperar")), (0, 0), ui);

    pag.secao("Núcleos e disco dos aplicativos de fundo");
    pag.caixa(Id::AfinidadeLigado, "Mandar os aplicativos de fundo para poucos núcleos durante o foco", ponte.afinidade_ligada(), false, (6, 2));
    let nucleos = ponte.nucleos_fundo();
    let texto_nucleos = format!(
        "esta máquina tem {}; o resto fica para o jogo",
        crate::ponte::plural(
            fisicos.max(ponte.nucleos_fisicos()) as usize,
            "núcleo",
            "núcleos",
        )
    );
    pag.linha_de(4, vec![
        rotulo("Núcleos para os aplicativos de fundo:"),
        combo(Id::NucleosFundo, nucleos.to_string(), 6),
        rotulo_nota(&texto_nucleos),
    ]);
    pag.explicacao(idx("cpu_afinidade"), texto_explicacao(idx("cpu_afinidade")), (0, 0), ui);
    pag.caixa(Id::DiscoLigado, "Baixar a prioridade de disco dos aplicativos de fundo", ponte.disco_ligado(), false, (10, 2));
    pag.explicacao(idx("cpu_prioridade_disco"), texto_explicacao(idx("cpu_prioridade_disco")), (0, 0), ui);

    pag.secao("Limitados nesta ativação do foco");
    let linha_mono = pag.linha(Fonte::Mono10);
    let altura_lista = linha_mono * 12 + px(escala, 16);
    pag.caixa_texto(RegiaoId::Caixa(1), dados.cpu_linhas, Fonte::Mono10, altura_lista, (0, 12), (10, 8));
}

// ---- aba Válvula de escape ---------------------------------------------

fn valvula(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.titulo("Válvula de escape");
    pag.caixa(Id::ValvulaLigado, "Ligar a válvula de escape", ponte.valvula_ligada(), false, (6, 2));
    if !ponte.valvula_ligada() {
        pag.y += px(escala, 2);
        pag.texto(
            "A válvula está desligada: ela não vai agir.",
            EstiloTexto::Aviso,
            pag.x,
            pag.largura_util,
        );
        pag.y += px(escala, 2);
    }
    for chave in ["valvula_como_trabalha", "valvula_erro_interno", "valvula_renascendo", "valvula_windows_recusando"] {
        let i = idx(chave);
        pag.explicacao(i, texto_explicacao(i), (0, 0), ui);
    }
    pag.linha_de(12, vec![
        rotulo("Limite do peso do próprio Modo Foco:"),
        campo(CampoId::ValvulaLimite, 56),
        rotulo("% da CPU inteira"),
    ]);
    for chave in ["valvula_cpu_propria", "valvula_fechamento_fora", "valvula_registro"] {
        let i = idx(chave);
        pag.explicacao(i, texto_explicacao(i), (0, 0), ui);
    }
    let linha_mono = pag.linha(Fonte::Mono10);
    let altura_registro = linha_mono * 10 + px(escala, 16);
    pag.caixa_texto(RegiaoId::Caixa(2), dados.valvula_registro, Fonte::Mono10, altura_registro, (6, 12), (10, 8));
}

// ---- aba Configurações --------------------------------------------------

fn configuracoes(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.titulo("Configurações");

    pag.caixa(Id::CfgReabrir, "Reabrir aplicativos fechados ao desativar o foco", ponte.config_bool("reabrir_fechadas", false), false, (6, 2));
    pag.explicacao(idx("config_reabrir"), texto_explicacao(idx("config_reabrir")), (0, 0), ui);

    pag.caixa(Id::CfgFecharVinculado, "Desativar o foco sozinho quando o aplicativo vinculado fechar", ponte.config_bool("restaurar_ao_fechar_jogo", false), false, (10, 2));
    pag.explicacao(idx("config_aplicativo_fechar"), texto_explicacao(idx("config_aplicativo_fechar")), (0, 0), ui);

    let perguntar_aberto = ponte.config_bool("perguntar_atualizacao_aberto", true);
    pag.caixa(Id::CfgAtualizacaoAberto, "Perguntar atualização com o aplicativo aberto", perguntar_aberto, false, (14, 2));
    pag.explicacao(idx("config_atualizacao"), texto_explicacao(idx("config_atualizacao")), (0, 0), ui);
    if perguntar_aberto {
        let minutos = update_interval_minutes(&ponte.config);
        let (opcao, personalizado) = if ui.intervalo_personalizado {
            ("Personalizado".to_string(), true)
        } else if UPDATE_INTERVALS.contains(&minutos) {
            (minutos.to_string(), false)
        } else {
            ("Personalizado".to_string(), true)
        };
        let mut pecas = vec![rotulo("Perguntar a cada"), combo(Id::IntervaloOpcao, opcao, 13)];
        if personalizado {
            pecas.push(campo(CampoId::IntervaloCustom, 50));
        }
        pecas.push(rotulo("minutos"));
        pag.linha_de(10, pecas);
    }

    pag.y += px(escala, 14);

    let mb_limite = ponte.config.get("limitador_ram_mb").and_then(|v| v.as_f64()).unwrap_or(1.0);
    let rotulo_ram = crate::exibicao::OPCOES_RAM
        .iter()
        .find(|(_, valor)| (*valor - mb_limite).abs() < f64::EPSILON)
        .map(|(nome, _)| nome.to_string())
        .unwrap_or_else(|| "Personalizado".to_string());
    let ram_personalizado = ui.ram_personalizado || rotulo_ram == "Personalizado";
    let mut pecas = vec![rotulo("Fechar quem voltar durante o foco com mais de"), combo(Id::RamOpcao, rotulo_ram.to_string(), 14)];
    if ram_personalizado {
        pecas.push(campo(CampoId::RamCustom, 64));
    }
    pecas.push(rotulo("MB"));
    pag.linha_de(0, pecas);
    pag.explicacao(idx("config_memoria_voltar"), texto_explicacao(idx("config_memoria_voltar")), (0, 0), ui);

    pag.caixa(Id::CfgJogoAbrir, "Oferecer ativar o foco quando um jogo abrir", ponte.config_bool("ativar_ao_abrir_jogo", false), false, (14, 2));
    pag.explicacao(idx("config_jogo_abrir"), texto_explicacao(idx("config_jogo_abrir")), (0, 0), ui);

    let (minimizar_ocultos, fechar_ocultos) = ponte.comportamento_janela();
    pag.caixa(Id::CfgFecharOcultos, "Fechar no X vai para os ícones ocultos (continua rodando)", fechar_ocultos, false, (14, 2));
    pag.caixa(Id::CfgMinimizarOcultos, "Minimizar vai para os ícones ocultos (continua rodando)", minimizar_ocultos, false, (6, 2));
    pag.explicacao(idx("config_icones_ocultos"), texto_explicacao(idx("config_icones_ocultos")), (0, 0), ui);

    pag.botao(Id::CfgAssistente, "Reabrir o assistente inicial", EstiloBotao::Secundario, (14, 2), true);
    pag.explicacao(idx("config_assistente"), texto_explicacao(idx("config_assistente")), (0, 0), ui);
    pag.botao(Id::CfgCopias, "Mandar cópias antigas para a Lixeira", EstiloBotao::Secundario, (14, 2), true);
    pag.explicacao(idx("config_copias_antigas"), texto_explicacao(idx("config_copias_antigas")), (0, 0), ui);
    pag.botao(Id::CfgLimpar, "Limpar perfis e configurações", EstiloBotao::Perigo, (18, 2), true);
    pag.explicacao(idx("config_limpar_dados"), texto_explicacao(idx("config_limpar_dados")), (0, 0), ui);
    pag.botao(Id::CfgDesinstalar, "Desinstalar o Modo Foco", EstiloBotao::Perigo, (14, 2), true);
    pag.explicacao(idx("config_desinstalar"), texto_explicacao(idx("config_desinstalar")), (0, 0), ui);
    pag.y += px(escala, 12);
}

// ---- aba Novidades ------------------------------------------------------

fn novidades(pag: &mut Pagina, ui: &UiEstado) {
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.titulo("Novidades");
    pag.texto(
        "O que mudou nas últimas versões. Clique na setinha da versão para ver os assuntos, e na seta do assunto para ler o que mudou.",
        EstiloTexto::Nota,
        pag.x,
        pag.largura_util,
    );
    pag.y += px(escala, 6);
    for (v, (versao, assuntos)) in NOVIDADES.iter().enumerate() {
        let chave_versao = CHAVE_NOVIDADES_VERSAO + v as u16;
        pag.assunto(chave_versao, versao, None, EstiloTexto::TituloVersao, (2, 2), ui);
        if ui.explicacoes_abertas.contains(&chave_versao) {
            let (x_fora, l_fora) = (pag.x, pag.largura_util);
            pag.x += px(escala, 18);
            pag.largura_util -= px(escala, 18);
            for (i, (titulo, texto)) in assuntos.iter().enumerate() {
                let chave = CHAVE_NOVIDADES_ASSUNTO + (v as u16) * 16 + i as u16;
                pag.assunto(chave, titulo, Some(texto), EstiloTexto::TituloExplicacao, (2, 2), ui);
            }
            pag.x = x_fora;
            pag.largura_util = l_fora;
        }
    }
    pag.y += px(escala, 10);
    pag.texto(
        "Quer ver as versões mais antigas a fundo? O histórico completo de cada versão fica no site:",
        EstiloTexto::Nota,
        pag.x,
        pag.largura_util,
    );
    pag.y += px(escala, 2);
    let altura = pag.linha(Fonte::Dez);
    pag.add(
        Id::Site,
        retangulo(pag.x, pag.y, pag.largura_util, altura + px(escala, 4)),
        Especie::Link {
            texto: SITE.to_string(),
        },
    );
    pag.y += altura + px(escala, 14);
}

// ---- aba Conexões -------------------------------------------------------
//
// As ligações entre perfis num lugar só (pedido de Josué em
// 2026-12-31): o que ativa junto com cada perfil de foco, criar
// ligação nova e desfazer. Mesmo modelo de dados de sempre
// (configuracoes.json + links de prioridade); nada muda no arquivo.

fn conexoes(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.titulo("Conexões");
    pag.texto(
        "Perfil ligado a um perfil de foco entra valendo junto ao ativar esse foco.",
        EstiloTexto::Nota,
        pag.x,
        pag.largura_util,
    );

    pag.secao("Ligações atuais");
    let mut alguma = false;
    for foco in ponte.nomes_perfis() {
        let cpu = ponte.ligado_ao_foco("cpu", &foco);
        let cfg = ponte.ligado_ao_foco("configuracao", &foco);
        let prios = crate::ponte::prioridades_do_perfil(&ponte.dados_prioridade, &foco);
        if cpu.is_none() && cfg.is_none() && prios.is_empty() {
            continue;
        }
        alguma = true;
        let com_pasta = match ponte.pasta_do_perfil(&foco) {
            Some(pasta) => format!("{foco} ({pasta})"),
            None => foco.clone(),
        };
        pag.y += px(escala, 6);
        pag.texto(&com_pasta, EstiloTexto::Secao, pag.x, pag.largura_util);
        if let Some(cpu) = &cpu {
            pag.linha_de(2, vec![
                rotulo(&format!("CPU: {cpu}")),
                botao(
                    Id::DesfazerConexao("cpu".to_string(), foco.clone(), cpu.clone()),
                    "Desfazer ligação de CPU",
                    EstiloBotao::Secundario,
                ),
            ]);
        }
        if let Some(cfg) = &cfg {
            pag.linha_de(2, vec![
                rotulo(&format!("Configuração: {cfg}")),
                botao(
                    Id::DesfazerConexao("configuracao".to_string(), foco.clone(), cfg.clone()),
                    "Desfazer ligação de configuração",
                    EstiloBotao::Secundario,
                ),
            ]);
        }
        for prio in &prios {
            pag.linha_de(2, vec![
                rotulo(&format!("Prioridade: {prio}")),
                botao(
                    Id::DesfazerConexao("prioridade".to_string(), foco.clone(), prio.clone()),
                    "Desfazer ligação de prioridade",
                    EstiloBotao::Secundario,
                ),
            ]);
        }
    }
    if !alguma {
        pag.texto(
            "Nenhuma ligação ainda. Crie a primeira aqui embaixo.",
            EstiloTexto::Nota,
            pag.x,
            pag.largura_util,
        );
        pag.y += px(escala, 2);
    }

    pag.secao("Criar ligação");
    let foco_escolhido = if ponte.nomes_perfis().iter().any(|n| *n == ui.conexao_foco) {
        ui.conexao_foco.clone()
    } else {
        ponte.perfil_atual.clone()
    };
    pag.linha_de(4, vec![
        rotulo("Perfil de foco:"),
        combo(Id::ConexaoFoco, foco_escolhido, 30),
    ]);
    pag.linha_de(4, vec![
        rotulo("Perfil de CPU:"),
        combo(Id::ConexaoCpu, ui.conexao_cpu.clone(), 30),
    ]);
    pag.linha_de(4, vec![
        rotulo("Perfil de configuração:"),
        combo(Id::ConexaoConfiguracao, ui.conexao_configuracao.clone(), 30),
    ]);
    pag.linha_de(4, vec![
        rotulo("Perfil de prioridade:"),
        combo(Id::ConexaoPrioridade, ui.conexao_prioridade.clone(), 30),
    ]);
    pag.linha_de(8, vec![botao(
        Id::CriarConexao,
        "Criar ligação",
        EstiloBotao::Primario,
    )]);
    pag.y += px(escala, 4);
    pag.texto(
        "\"Não ligar\" não cria nem desfaz ligação. Para desfazer, use o botão da ligação aqui em cima.",
        EstiloTexto::Nota,
        pag.x,
        pag.largura_util,
    );
    pag.y += px(escala, 12);
}

// ---- aba Ajuda ----------------------------------------------------------

fn ajuda(pag: &mut Pagina) {
    let escala = pag.escala;
    let viewport = retangulo(px(escala, 14), px(escala, 12), pag.largura - px(escala, 28), pag.altura - px(escala, 24));
    pag.entrar_regiao(RegiaoId::Ajuda, viewport, altura_ret(viewport), false);
    pag.x = 0;
    pag.y = 0;
    pag.largura_util = largura_ret(viewport);
    for linha in AJUDA.split('\n') {
        // Cabeçalho de seção da Ajuda: linha curta toda em caixa alta
        // ("COMO USAR", "PERFIS", "SEGURANÇA"...). Só formatação.
        let cabecalho = !linha.is_empty()
            && linha.len() < 40
            && linha.chars().any(|c| c.is_alphabetic())
            && linha.chars().all(|c| !c.is_lowercase());
        if linha.is_empty() {
            pag.y += px(escala, 8);
        } else if cabecalho {
            pag.y += px(escala, 6);
            pag.texto(linha, EstiloTexto::AjudaTitulo, 0, pag.largura_util);
            pag.y += px(escala, 4);
        } else {
            pag.texto(linha, EstiloTexto::Ajuda, 0, pag.largura_util);
            pag.y += px(escala, 6);
        }
    }
    let indice = pag.regiao;
    pag.regioes[indice].altura = pag.y.max(altura_ret(viewport));
    pag.voltar_regiao(0, 0, pag.altura, pag.largura);
    // Página inteira é a caixa: sem rolagem da página, só da caixa.
    if let Some(r) = pag.regioes.first_mut() {
        r.altura = pag.altura;
    }
}


// ---- aba Perfis ---------------------------------------------------------
//
// Tela única de perfis: foco (em pastas recolhíveis), prioridade, CPU
// e configuração do app. Marcar seleciona (azul) para exportar e para
// agrupar; botão direito abre Marcar/Desmarcar, Detalhes, Duplicar,
// Renomear e Exportar este perfil. Perfil de foco ligado a CPU ou
// configuração marca o ligado junto, e o nome ligado aparece ao lado
// do perfil de CPU/configuração com a pasta entre parênteses.

fn linha_perfil(pag: &mut Pagina, ui: &UiEstado, tipo: &str, nome: &str, rotulo: String, recuo: i32) {
    let escala = pag.escala;
    let marcado = ui
        .perfis_selecionados
        .contains(&(tipo.to_string(), nome.to_string()));
    let altura_rotulo = altura_rotulo(
        pag.tela,
        Fonte::Dez,
        &rotulo,
        (pag.largura_util - px(escala, recuo + 30)).max(1),
    );
    let altura = altura_rotulo.max(pag.linha(Fonte::Dez)).max(px(escala, 22));
    let topo = pag.y;
    pag.add(
        Id::PerfilLinha(tipo.to_string(), nome.to_string()),
        retangulo(
            pag.x + px(escala, recuo),
            topo,
            pag.largura_util - px(escala, recuo),
            altura,
        ),
        Especie::PerfilLinha {
            texto: rotulo,
            marcado,
        },
    );
    pag.y += altura + px(escala, 2);
}

fn rotulo_foco_perfil(ponte: &EstadoPonte, nome: &str, sem_grupo: bool) -> String {
    let mut rotulo = format!(
        "{} · {}",
        nome,
        crate::ponte::plural(
            ponte.aplicativos_do_perfil(nome).len(),
            "aplicativo fica aberto",
            "aplicativos ficam abertos",
        )
    );
    if sem_grupo {
        rotulo.push_str(" · sem pasta");
    }
    if let Some(cpu) = ponte.ligado_ao_foco("cpu", nome) {
        rotulo.push_str(&format!(" · CPU: {cpu}"));
    }
    if let Some(cfg) = ponte.ligado_ao_foco("configuracao", nome) {
        rotulo.push_str(&format!(" · Configuração: {cfg}"));
    }
    rotulo
}

/// "Limitador 5% - Assetto Corsa (Jogos) - Estudo (Geral)".
fn rotulo_ligado(ponte: &EstadoPonte, tipo: &str, nome: &str) -> String {
    let mut rotulo = nome.to_string();
    for (foco, pasta) in ponte.focos_ligados(tipo, nome) {
        match pasta {
            Some(pasta) => rotulo.push_str(&format!(" - {foco} ({pasta})")),
            None => rotulo.push_str(&format!(" - {foco}")),
        }
    }
    rotulo
}

fn perfis(pag: &mut Pagina, dados: &DadosPagina, ui: &UiEstado) {
    if let Some((tipo, nome)) = &ui.detalhes_perfil {
        detalhes_perfil(pag, dados, ui, tipo, nome);
        return;
    }
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.titulo("Perfis");
    pag.texto(
        "Selecione perfis para exportar ou agrupar. Botão direito num perfil abre Detalhes, Duplicar, Renomear e Exportar este perfil.",
        EstiloTexto::Nota,
        pag.x,
        pag.largura_util,
    );
    let selecionados = ui.perfis_selecionados.len();
    pag.linha_de(10, vec![
        botao(
            Id::ExportarSelecionados,
            &format!("Exportar selecionados ({selecionados})"),
            EstiloBotao::Primario,
        ),
        botao(Id::ImportarPerfis, "Importar perfis…", EstiloBotao::Secundario),
        botao(
            Id::AgruparDesagrupar,
            if ui.agrupado { "Desagrupar marcados" } else { "Agrupar marcados em pasta" },
            EstiloBotao::Secundario,
        ),
        botao(Id::BackupPerfis, "Exportar backup de tudo", EstiloBotao::Secundario),
    ]);

    // "Quando abrir jogo/aplicativo, oferecer perfil" mora aqui na
    // aba Perfis (pedido de Josué em 2026-12-31), não mais no Foco.
    pag.secao("Quando abrir um aplicativo");
    let nomes = ponte.nomes_perfis();
    // Vínculo: "Quando abrir:" [texto] "oferecer o perfil:" [perfil] [Vincular] [Remover vínculo]
    let mapa_vinculo = mapa_exibicao(&nomes, 24);
    let exibido_vinculo = mapa_vinculo
        .iter()
        .find(|(_, completo)| **completo == ui.vinculo_perfil)
        .map(|(e, _)| e.clone())
        .or_else(|| mapa_vinculo.iter().find(|(_, completo)| **completo == ponte.perfil_atual).map(|(e, _)| e.clone()))
        .unwrap_or_default();
    pag.linha_de(6, vec![
        rotulo("Quando abrir:"),
        campo(CampoId::VinculoNome, 150),
        rotulo("oferecer o perfil:"),
        combo(Id::VinculoPerfil, exibido_vinculo, 24),
        botao(Id::Vincular, "Vincular", EstiloBotao::Secundario),
        botao(Id::RemoverVinculo, "Remover vínculo deste aplicativo", EstiloBotao::Secundario),
    ]);
    // Complemento do "Quando abrir": aplicativos abertos cujo nome
    // comeca com o que foi digitado, sem importar maiuscula/minuscula.
    // Clicar numa sugestao preenche o campo.
    let digitado = dados.texto_campo(CampoId::VinculoNome);
    let digitado_limpo = digitado.trim().to_lowercase();
    if !digitado_limpo.is_empty() {
        // Sugestao mostra o nome identificado ("Assetto Corsa")
        // mas preenche o executavel filho (acs.exe).
        let sugestoes: Vec<(String, String)> = dados.foto.linhas.iter()
            .filter(|l| (l.nome.to_lowercase().starts_with(&digitado_limpo)
                || l.lower.starts_with(&digitado_limpo))
                && l.lower != digitado_limpo)
            .map(|l| (l.nome.clone(), l.lower.clone()))
            .take(6)
            .collect();
        if !sugestoes.is_empty() {
            let x_sug = pag.x + pag.tela.medir(Fonte::Dez, "Quando abrir:").cx + px(escala, 6);
            for (nome, exe) in sugestoes {
                pag.add(
                    Id::SugestaoVinculo(exe),
                    retangulo(x_sug, pag.y + px(escala, 2), px(escala, 240), px(escala, 26)),
                    Especie::Botao { texto: nome, estilo: EstiloBotao::Secundario, habilitado: true },
                );
                pag.y += px(escala, 28);
            }
            pag.y += px(escala, 2);
        }
    }
    let vinculados: Vec<String> = ponte
        .vinculos
        .iter()
        .map(|(exe, perfil)| format!("{exe} oferece {}", nome_exibicao(perfil, NOME_PERFIL_LIMITE_VINCULO)))
        .collect();
    let texto_vinculos = if vinculados.is_empty() {
        "Nenhum aplicativo vinculado ainda.".to_string()
    } else {
        format!("Vinculados: {}", vinculados.join("; "))
    };
    pag.y += px(escala, 2);
    pag.texto(&texto_vinculos, EstiloTexto::Nota, pag.x, pag.largura_util);
    pag.y += px(escala, 2);
    pag.explicacao(idx("foco_vinculo_processo"), texto_explicacao(idx("foco_vinculo_processo")), (0, 0), ui);

    pag.secao("Perfis de foco");
    let grupos = ponte.grupos_perfis();
    let agrupados: BTreeSet<String> = grupos
        .iter()
        .flat_map(|(_, membros)| membros.iter().cloned())
        .collect();
    for (pasta, membros) in &grupos {
        let recolhido = ui.grupos_recolhidos.contains(pasta);
        let todos_marcados = membros.iter().all(|m| {
            ui.perfis_selecionados
                .contains(&("foco".to_string(), m.clone()))
        });
        let topo = pag.y;
        let altura = pag.linha(Fonte::Dez).max(px(escala, 24));
        pag.add(
            Id::GrupoSeta(pasta.clone()),
            retangulo(pag.x, topo, px(escala, 20), altura),
            Especie::Seta {
                titulo: if recolhido {
                    format!("Mostrar perfis da pasta {pasta}")
                } else {
                    format!("Esconder perfis da pasta {pasta}")
                },
                aberta: !recolhido,
                estilo_titulo: EstiloTexto::Corpo,
                sem_titulo: true,
            },
        );
        pag.add(
            Id::GrupoCabecalho(pasta.clone()),
            retangulo(pag.x + px(escala, 20), topo, pag.largura_util - px(escala, 20), altura),
            Especie::PerfilLinha {
                texto: format!("{} · {}", pasta, crate::ponte::plural(membros.len(), "perfil", "perfis")),
                marcado: todos_marcados,
            },
        );
        pag.y += altura + px(escala, 2);
        if !recolhido {
            for nome in membros {
                let rotulo = rotulo_foco_perfil(ponte, nome, false);
                linha_perfil(pag, ui, "foco", nome, rotulo, 24);
            }
        }
    }
    for nome in ponte.nomes_perfis() {
        if !agrupados.contains(&nome) {
            let rotulo = rotulo_foco_perfil(ponte, &nome, !grupos.is_empty());
            linha_perfil(pag, ui, "foco", &nome, rotulo, 0);
        }
    }

    pag.secao("Perfis de CPU");
    let cpus = ponte.nomes_ajustes("cpu");
    if cpus.is_empty() {
        pag.texto(
            "Nenhum ainda. Crie um das configurações atuais do limitador e ligue a um perfil de foco nos Detalhes.",
            EstiloTexto::Nota,
            pag.x,
            pag.largura_util,
        );
        pag.y += px(escala, 2);
    }
    for nome in &cpus {
        let rotulo = rotulo_ligado(ponte, "cpu", nome);
        linha_perfil(pag, ui, "cpu", nome, rotulo, 0);
    }
    pag.linha_de(6, vec![botao(
        Id::NovoPerfilCpu,
        "Novo perfil de CPU das configurações atuais",
        EstiloBotao::Secundario,
    )]);

    pag.secao("Perfis de configuração");
    let configs = ponte.nomes_ajustes("configuracao");
    if configs.is_empty() {
        pag.texto(
            "Nenhum ainda. Crie um das configurações atuais e ligue a um perfil de foco nos Detalhes.",
            EstiloTexto::Nota,
            pag.x,
            pag.largura_util,
        );
        pag.y += px(escala, 2);
    }
    for nome in &configs {
        let rotulo = rotulo_ligado(ponte, "configuracao", nome);
        linha_perfil(pag, ui, "configuracao", nome, rotulo, 0);
    }
    pag.linha_de(6, vec![botao(
        Id::NovoPerfilConfiguracao,
        "Novo perfil de configuração das atuais",
        EstiloBotao::Secundario,
    )]);

    pag.secao("Perfis de prioridade");
    for nome in ponte.nomes_prioridade() {
        let niveis = ponte
            .dados_prioridade
            .get("profiles")
            .and_then(|p| p.get(&nome))
            .and_then(|v| v.as_object())
            .map(|o| o.len())
            .unwrap_or(0);
        linha_perfil(
            pag,
            ui,
            "prioridade",
            &nome,
            format!("{nome} · {}", crate::ponte::plural(niveis, "aplicativo", "aplicativos")),
            0,
        );
    }
    pag.y += px(escala, 12);
}

/// Detalhes de um perfil: setinha de voltar no canto superior
/// esquerdo e as configurações reais dele, linha por linha.
fn detalhes_perfil(pag: &mut Pagina, dados: &DadosPagina, _ui: &UiEstado, tipo: &str, nome: &str) {
    let ponte = dados.ponte;
    let escala = pag.escala;
    pag.x = px(escala, 22);
    pag.largura_util = (pag.largura - px(escala, 22) - px(escala, 14)).max(1);
    pag.y += px(escala, 10);
    pag.add(
        Id::DetalhesVoltar,
        retangulo(pag.x, pag.y, px(escala, 110), px(escala, BOTAO_ALTURA)),
        Especie::Botao {
            texto: "← Voltar".to_string(),
            estilo: EstiloBotao::Secundario,
            habilitado: true,
        },
    );
    pag.y += px(escala, BOTAO_ALTURA);
    let rotulo_tipo = match tipo {
        "foco" => "perfil de foco",
        "cpu" => "perfil de CPU",
        "configuracao" => "perfil de configuração",
        _ => "perfil de prioridade",
    };
    pag.titulo(&format!("Detalhes — {nome}"));
    pag.texto(
        &format!("Tipo: {rotulo_tipo}"),
        EstiloTexto::Nota,
        pag.x,
        pag.largura_util,
    );
    pag.y += px(escala, 8);
    let mut linhas: Vec<String> = Vec::new();
    match tipo {
        "foco" => {
            let aplicativos = ponte.aplicativos_do_perfil(nome);
            linhas.push(format!(
                "Pasta: {}",
                ponte.pasta_do_perfil(nome).unwrap_or_else(|| "sem pasta".to_string())
            ));
            linhas.push(crate::ponte::plural(
                aplicativos.len(),
                "aplicativo fica aberto",
                "aplicativos ficam abertos",
            ));
            if aplicativos.is_empty() {
                linhas.push("Nenhum aplicativo marcado neste perfil.".to_string());
            } else {
                linhas.push(aplicativos.join(", "));
            }
            let prioridades = crate::ponte::prioridades_do_perfil(&ponte.dados_prioridade, nome);
            linhas.push(format!(
                "Prioridade ligada: {}",
                if prioridades.is_empty() {
                    "nenhuma".to_string()
                } else {
                    prioridades.join(", ")
                }
            ));
        }
        "cpu" => {
            let ajustes = ponte.ajustes_do_perfil("cpu", nome);
            if ajustes.as_object().map(|o| o.is_empty()).unwrap_or(true) {
                linhas.push("Nenhum ajuste guardado neste perfil: ligar não muda nada.".to_string());
            } else {
                linhas.extend(crate::ponte::linhas_ajustes_cpu(&ajustes));
            }
            linhas.push(format!("Ligado a: {}", ligados_texto(ponte, "cpu", nome)));
        }
        "configuracao" => {
            let ajustes = ponte.ajustes_do_perfil("configuracao", nome);
            if ajustes.as_object().map(|o| o.is_empty()).unwrap_or(true) {
                linhas.push("Nenhum ajuste guardado neste perfil: ligar não muda nada.".to_string());
            } else {
                linhas.extend(crate::ponte::linhas_ajustes_configuracao(&ajustes));
            }
            linhas.push(format!("Ligado a: {}", ligados_texto(ponte, "configuracao", nome)));
        }
        _ => {
            let niveis = ponte
                .dados_prioridade
                .get("profiles")
                .and_then(|p| p.get(nome))
                .and_then(|v| v.as_object())
                .map(|o| {
                    o.iter()
                        .map(|(exe, nivel)| format!("{exe}: {}", nivel.as_str().unwrap_or("")))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            linhas.push(crate::ponte::plural(
                niveis.len(),
                "aplicativo com nível",
                "aplicativos com nível",
            ));
            linhas.extend(niveis);
        }
    }
    for linha in &linhas {
        pag.texto(linha, EstiloTexto::Corpo, pag.x, pag.largura_util);
        pag.y += px(escala, 4);
    }
    if tipo == "foco" {
        // Ligar/desligar CPU e configuração deste perfil de foco.
        pag.secao("Ligar a este perfil");
        let cpu_atual = ponte
            .ligado_ao_foco("cpu", nome)
            .unwrap_or_else(|| "Não ligar".to_string());
        pag.linha_de(4, vec![
            rotulo("Perfil de CPU:"),
            combo(Id::DetalheCpuLigada, cpu_atual, 24),
        ]);
        let cfg_atual = ponte
            .ligado_ao_foco("configuracao", nome)
            .unwrap_or_else(|| "Não ligar".to_string());
        pag.linha_de(4, vec![
            rotulo("Perfil de configuração:"),
            combo(Id::DetalheConfigLigada, cfg_atual, 24),
        ]);
        pag.texto(
            "Perfil ligado entra valendo ao ativar este foco. Sem ligação, nada muda.",
            EstiloTexto::Nota,
            pag.x,
            pag.largura_util,
        );
    }
    pag.y += px(escala, 12);
}

fn ligados_texto(ponte: &EstadoPonte, tipo: &str, nome: &str) -> String {
    let ligados = ponte.focos_ligados(tipo, nome);
    if ligados.is_empty() {
        return "nenhum perfil de foco".to_string();
    }
    ligados
        .iter()
        .map(|(foco, pasta)| match pasta {
            Some(pasta) => format!("{foco} ({pasta})"),
            None => foco.clone(),
        })
        .collect::<Vec<_>>()
        .join(" - ")
}
