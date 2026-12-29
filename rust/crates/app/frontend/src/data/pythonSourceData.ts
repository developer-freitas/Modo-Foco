// Textos e constantes do desenho original (protótipo Gemini, copiados do
// modo_foco.pyw): explicações, novidades, ajuda, níveis e validações.
// Estado real (perfis, aplicativos, assistente, versão, núcleos) vem do
// back end Rust pelo snapshot — nada de dado simulado aqui.

import appIconUrl from '../assets/modo_foco.png';

export const SITE_MODO_FOCO = 'https://developer-freitas.github.io/Modo-Foco/';
// Ícone embutido no bundle como data URI (assetsInlineLimit no vite.config):
// o HTML final não depende de arquivo externo.
export const APP_ICON_URL: string = appIconUrl;

export type TabId =
  | 'Foco'
  | 'Prioridade'
  | 'Limitador de CPU'
  | 'Válvula de escape'
  | 'Configurações'
  | 'Novidades'
  | 'Ajuda';

export const TAB_ORDER: TabId[] = [
  'Foco',
  'Prioridade',
  'Limitador de CPU',
  'Válvula de escape',
  'Configurações',
  'Novidades',
  'Ajuda',
];

export const PRIORITY_LEVELS = [
  'Tempo real',
  'Alta',
  'Acima do normal',
  'Normal',
  'Abaixo do normal',
  'Baixa',
] as const;

export type PriorityLevel = (typeof PRIORITY_LEVELS)[number];

export const UPDATE_INTERVALS = [5, 10, 15, 30, 60, 120] as const;
export const UPDATE_CUSTOM_MAX_MINUTES = 1440;
export const RAM_LIMIT_MAX_MB = 65536;
export const CPU_TRIGGER_MAX_SECONDS = 30;
export const CPU_MIN_PERCENT = 0.1;
export const CPU_MAX_PERCENT = 100.0;
export const CPU_PERCENT_AVISO = 1.0;
export const CPU_COMPENSACAO = 0.08;
export const CPU_TETO_EFETIVO_PISO = 0.5;
export const VALVULA_CPU_MIN = 1;
export const VALVULA_CPU_MAX = 50;

export const RAM_OPTIONS: Array<{ label: string; value: number }> = [
  { label: 'Desligado', value: 0 },
  { label: '250 MB', value: 250 },
  { label: '500 MB', value: 500 },
  { label: '1 GB', value: 1024 },
  { label: '2 GB', value: 2048 },
];

export const CPU_CORE_OPTIONS: Array<{ label: string; cores: number }> = [
  { label: 'Meio núcleo', cores: 0.5 },
  { label: 'Um núcleo', cores: 1.0 },
  { label: 'Dois núcleos', cores: 2.0 },
];

export const CPU_CUSTOM_LABEL = 'Personalizado';

export const NOME_PERFIL_LIMITE_FOCO = 36;
export const NOME_PERFIL_LIMITE_PRIORIDADE = 27;
export const NOME_PERFIL_LIMITE_VINCULO = 30;
export const NOME_PERFIL_LIMITE_MENSAGEM = 60;

export const TITULOS_EXPLICACOES = {
  foco_pode_rodar: 'O que pode rodar',
  config_reabrir: 'Reabrir ao desativar',
  config_aplicativo_fechar: 'Quando o aplicativo fechar',
  config_atualizacao: 'Perguntas de atualização',
  config_memoria_voltar: 'Memória de quem voltar',
  config_jogo_abrir: 'Quando um jogo abrir',
  config_icones_ocultos: 'Ícones ocultos',
  config_copias_antigas: 'Cópias antigas na pasta',
  config_desinstalar: 'Desinstalar o Modo Foco',
  config_limpar_dados: 'Limpar perfis e configurações',
  cpu_como_trabalha: 'Como o limitador trabalha',
  cpu_desligado_padrao: 'Desligado é o padrão',
  cpu_limite_aplicativo: 'Limite por aplicativo',
  cpu_quanto_nesta_maquina: 'Quanto isso é nesta máquina',
  cpu_ajuste_media: 'Ajuste para a média ficar no limite',
  cpu_esperar: 'Esperar antes de limitar',
  prioridade_aplicativos: 'Prioridade dos aplicativos',
  prioridade_perfis_ligados: 'Perfis de foco ligados',
  foco_compartilhar: 'Compartilhar perfil',
  prioridade_compartilhar: 'Compartilhar perfil',
  foco_vinculo_processo: 'Abrir um aplicativo e oferecer o perfil',
  valvula_como_trabalha: 'Como a válvula trabalha',
  valvula_erro_interno: 'Erro interno repetido',
  valvula_renascendo: 'Aplicativo que abre de novo sem parar',
  valvula_windows_recusando: 'Windows recusando o limite',
  valvula_cpu_propria: 'O próprio Modo Foco pesando',
  valvula_fechamento_fora: 'Nunca fechar fora da lista conhecida',
  valvula_registro: 'O que a válvula já fez',
  cpu_afinidade: 'Núcleos só para o fundo',
  cpu_prioridade_disco: 'Fila do disco',
  config_assistente: 'Assistente inicial',
} as const;

export type ExplanationKey = keyof typeof TITULOS_EXPLICACOES;

export const NOVIDADES: Array<{
  versao: string;
  assuntos: Array<{ titulo: string; texto: string }>;
}> = [
  {
    versao: 'v1.14',
    assuntos: [
      {
        titulo: 'Válvula de escape',
        texto:
          'Aba própria, ligada por padrão. Se algo der problema, ela ignora o que ia dar errado, registra e avisa depois, sem roubar sua tela. Só na décima vez do mesmo problema ela desliga a parte com problema.',
      },
      {
        titulo: 'Aplicativo vinculado ao perfil',
        texto:
          'Vincule um aplicativo a um perfil: quando ele abrir com o Modo Foco aberto, ele oferece o perfil vinculado, perguntando toda vez, com a prioridade ligada já marcada junto.',
      },
      {
        titulo: 'Núcleos e disco do fundo',
        texto:
          'Na aba Limitador de CPU, duas opções novas desligadas por padrão: mandar o fundo para poucos núcleos, você escolhe quantos, e baixar a prioridade de disco dele. Valem só durante o foco e restauram ao desativar.',
      },
      {
        titulo: 'Assistente dentro da janela',
        texto:
          'Na primeira abertura, um cartão dentro do próprio Modo Foco explica cada coisa, aba por aba. Continuar avança item a item, pular etapa pula a aba inteira. Atualização mostra só o que chegou de novo.',
      },
    ],
  },
  {
    versao: 'v1.13',
    assuntos: [
      {
        titulo: 'Pasta só com o executável',
        texto:
          'Na pasta visível fica só o ModoFoco.exe. As peças internas moram escondidas na pasta de dados do usuário, junto dos perfis, e se montam sozinhas na primeira abertura, mesmo depois de atualizar.',
      },
      {
        titulo: 'Desinstalar e limpar, separados',
        texto:
          'Em Configurações, Desinstalar tira o Modo Foco de vez, com peças, atalhos e perfis. Limpar apaga só perfis e configurações e deixa o aplicativo como novo. Os dois perguntam antes e mandam para a Lixeira.',
      },
      {
        titulo: 'Minimizar e fechar',
        texto:
          'Minimizar fica na barra de tarefas. Fechar no X vai para os ícones ocultos e o Modo Foco continua rodando; sair de verdade é pelo menu do ícone.',
      },
    ],
  },
  {
    versao: 'v1.12',
    assuntos: [
      {
        titulo: 'Perfis mudaram de casa',
        texto:
          'Perfis e configurações agora moram na pasta de dados do usuário, então atualizar não apaga perfil. Na primeira abertura, se ficarem cópias antigas na pasta do aplicativo, ele pergunta se quer excluir para não poluir.',
      },
      {
        titulo: 'Exportar e importar vários perfis',
        texto:
          'Ao exportar, dá para marcar vários perfis e juntar tudo num arquivo só para mandar a um amigo, ou gerar um arquivo por perfil. Importar valida tudo antes e recusa perfil fora do padrão, sem mexer nos seus.',
      },
      {
        titulo: 'Aba Novidades com link para o site',
        texto:
          'Esta aba conta, curto e com setinha, o que mudou nas últimas três versões. Embaixo dela tem o link para o site, onde fica o histórico completo.',
      },
      {
        titulo: 'Licença nova',
        texto:
          'Uso pessoal continua grátis e o código continua aberto para ler, estudar e contribuir. Uso comercial só com permissão do autor.',
      },
    ],
  },
];

export const HELP_TEXT = `COMO USAR

1. Escolha o perfil no topo: Battlefield solo, Battlefield + WhatsApp ou Estudo.
2. Marque o que PODE rodar. O resto da lista fecha ao ativar.
3. Clique no botão azul ATIVAR FOCO e confirme a lista do que vai fechar.
4. Para voltar ao normal, clique no mesmo botão, agora vermelho: DESATIVAR FOCO.

PERFIS

Salvar perfil: ajuste as marcações e clique em Salvar perfil.
Novo perfil: clique em Novo perfil, dê um nome e ajuste as marcações.
Exemplo: perfil "Battlefield + Discord", marcando o jogo e o Discord.
Compartilhar perfil: Exportar perfil abre a lista de todos os perfis, de foco e de prioridade, para marcar os que quer exportar, do jeito que estão salvos. Perfil de foco leva junto os aplicativos vinculados a ele, para quem importar já ficar com o vínculo. Com a caixa "Juntar os perfis marcados num arquivo só" marcada, sai um arquivo com todos; desmarcada, sai um arquivo para cada perfil. Importar perfil lê arquivo de um perfil ou de vários juntos, e vínculo pode apontar para perfil que veio no mesmo arquivo. Só entra aplicativo que o Modo Foco já conhece e nível de prioridade que existe; se um perfil do arquivo estiver errado ou oferecer risco, o arquivo inteiro é recusado com o motivo, sem mexer nos seus perfis e sem importar metade. Se já existir perfil com o mesmo nome, você escolhe substituir ou guardar os dois, perfil por perfil.
Onde ficam os dados: perfis, prioridades e configurações moram na pasta de dados do usuário do Windows, fora da pasta do aplicativo. Atualizar o aplicativo não apaga perfil nenhum. Se ainda houver cópia antiga na pasta do aplicativo, ele pergunta se quer mandar para a Lixeira para deixar a pasta limpa; mantendo, não pergunta de novo, e dá para limpar depois em Configurações, em "Limpar cópias antigas da pasta". Durante o foco esse aviso espera, para não aparecer no meio do jogo.

Perfis que já vêm prontos:

- Battlefield solo: só o Battlefield 4, o EA app e a Steam rodam. Todo o resto fecha. Para jogar sem nada disputando memória e processador.
- Battlefield + WhatsApp: o mesmo do solo, mas o WhatsApp fica aberto junto, para não perder mensagem enquanto joga.
- Estudo: só o VS Code e o Chrome rodam. Fecha jogo, loja, conversa e o resto, para estudar e programar sem distração pesando no PC.

SEGURANÇA

- Só fecha aplicativo conhecido: navegador, Steam, Epic, Discord, WhatsApp, VS Code, ChatGPT, BlueStacks, OneDrive e parecidos.
- Serviço, parte interna do Windows, licença e qualquer aplicativo desconhecido NUNCA fecham, nem aparecem na lista. Acer, AMD, Realtek, AVG, CODESYS e proteção contra trapaça em jogo ficam intocados.
- Aplicativo com trabalho não salvo pede para salvar antes de fechar.
- Antes de fechar qualquer coisa, o programa mostra a lista e pede sua confirmação.

DESEMPENHO

Ao ativar: energia em desempenho máximo e prioridade alta no que ficou rodando, como o jogo.
Ao desligar: a energia volta ao plano anterior e o que foi fechado reabre.

ABA PRIORIDADE

Lista os aplicativos conhecidos que estão rodando. Marque o aplicativo, escolha o nível (Tempo real, Alta, Acima do normal, Normal, Abaixo do normal ou Baixa, igual ao Gerenciador de Tarefas) e clique em Aplicar prioridade. O perfil de prioridade salvo é reaplicado sozinho a cada 30 segundos somente durante o foco; sem foco, nada é reaplicado.
Tempo real pode travar o PC: use só se souber o que está fazendo.

PÁGINAS DENTRO DE APLICATIVOS (WEBVIEW2)

Alguns programas mostram página da internet por dentro usando uma parte do Edge chamada WebView2. Ela aparece na lista com o nome do aplicativo principal, por exemplo "WebView2 do Muse", e só fecha junto com ele, nunca sozinha com ele aberto. Se o aplicativo principal já fechou e ela ficou aberta, fecha sozinha.
A parte do Edge usada pelo próprio Windows (Widgets, pesquisa) não aparece nem fecha; o rodapé da lista mostra quanta memória ela ocupa.
Na lista, aplicativo com setinha ao lado tem ajudantes: clique na setinha para ver, um pouco para dentro, quem vai junto com ele. Fechado, os ajudantes não ocupam espaço.
Nas abas, assunto com setinha ao lado tem texto escondido: clique na setinha para ler, clique de novo para esconder. Fechado, só o nome do assunto aparece e a tela fica limpa.

ABA LIMITADOR DE CPU

Durante o foco, aplicativo fora do perfil que passar do limite pelo tempo escolhido fica segurado nesse limite. O limite vale para o aplicativo somado com os ajudantes dele. Se o mesmo programa desconhecido estiver aberto em várias cópias, cada cópia tem o próprio limite.
Você pode escolher meio, um ou dois núcleos (núcleo é uma parte do processador), ou escrever a porcentagem de todo o processador, por exemplo 6,2. A aba mostra quanto isso representa nesta máquina.
Esperar zero segundo limita assim que o uso passar do limite. Para liberar, o uso precisa acalmar abaixo do limite por alguns segundos.
Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor. Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.
Quem está no perfil nunca é limitado. Parte interna do Windows e serviço nunca são tocados. Na dúvida, o Modo Foco não limita e escreve o motivo na lista.
Desligado é o padrão: quem decide é você. Sem aviso na tela durante o foco: a lista de quem está limitado fica na própria aba e mantém, enquanto o foco estiver ativo, quem já foi limitado desta vez, mesmo depois de acalmar ou fechar. Desativar o foco limpa a lista.

VÍNCULO DE APLICATIVO A PERFIL

Na aba Foco, escreva o nome de um jogo ou qualquer aplicativo e vincule a um perfil. Quando ele abrir com o Modo Foco aberto, ele pergunta qual perfil usar, toda vez, e dá para escolher também o perfil de prioridade; o ligado ao perfil de foco já vem marcado junto. Nada ativa sozinho sem você aceitar. Exportar o perfil leva o vínculo junto.

CONFIGURAÇÕES

Reabrir aplicações fechadas ao desativar: reabre o aplicativo, não a sessão. Aba, documento ou conversa do jeito que estava não volta; o programa abre de novo do começo.
Desativar o foco sozinho quando o aplicativo vinculado fechar: vale para qualquer aplicativo vinculado ao perfil em uso, não só jogo conhecido. Ele fechou e ficou fechado por alguns segundos, o foco desliga sozinho.
Fechar quem voltar com mais de X MB: desligado é o padrão e ninguém é fechado de novo. Escolhendo um valor, aplicativo conhecido fora do perfil que reabrir durante o foco usando mais memória que ele é fechado de novo. Cuidado com aplicativo que o Windows reabre sozinho: ele pode entrar num ciclo de fechar e voltar.

VÁLVULA DE ESCAPE

Aba própria, ligada por padrão, com liga e desliga. Se der problema, ela ignora o que ia dar errado, continua rodando e deixa o aviso esperando na telinha de registro da aba Foco, para você ver depois: tentou tal coisa, não conseguiu, foi ignorado. Nada desliga e nenhum aviso rouba a tela no meio da partida. Só se o mesmo problema se repetir 10 vezes ela desliga a parte com problema e avisa, porque ignorar para sempre esconderia o defeito. Exceção: o peso do próprio Modo Foco é verificado em janela: ligou o foco, espera 1 minuto, verifica por 30 segundos a cada segundo e, passando do limite em 10 das 30 verificações, desliga o foco na hora e avisa. O limite nasce em 10% do processador e dá para mudar de 1% a 50% na aba da válvula. Antes de fechar qualquer coisa, a lista de aplicativos conhecidos é conferida: fora dela, não fecha.

NÚCLEOS E FILA DO DISCO

Na aba Limitador de CPU, duas opções desligadas por padrão: mandar o aplicativo de fundo para poucos núcleos (você escolhe quantos, pelos núcleos reais da máquina) e baixar a prioridade de disco dele para o jogo passar na frente na fila. Só durante o foco, só fora do perfil, e tudo volta ao desativar.

ASSISTENTE INICIAL

Na instalação nova ele apresenta tudo, aba por aba e uma coisa de cada vez: Continuar mostra a próxima coisa da mesma aba, Pular etapa pula a aba inteira e Pular assistente encerra tudo. Numa atualização, ele apresenta só o que mudou naquela versão. Dá para reabrir quando quiser em Configurações.

ÍCONES OCULTOS

Aqueles ícones são programas em segundo plano. Quando o Modo Foco fecha o programa, o ícone some junto.`;

// ---- Funções puras copiadas da lógica do Python ----

function trechoEPalavra(trecho: string): boolean {
  let letras = 0;
  let digitos = 0;
  for (const c of trecho) {
    if (/\p{L}/u.test(c)) letras += 1;
    else if (/[0-9]/.test(c)) digitos += 1;
  }
  return letras >= 2 || digitos >= 2;
}

function sufixoPalavrasOcultas(quantidade: number): string {
  return quantidade <= 0 ? ' …' : ` +${quantidade}`;
}

export function nomeExibicao(nome: string, limite: number): string {
  const texto = nome ?? '';
  if (texto.length <= limite) return texto;
  const matches = Array.from(texto.matchAll(/\S+/g));
  if (matches.length === 0) return texto.slice(0, limite);
  const ePalavra = matches.map((m) => trechoEPalavra(m[0]));
  const totalPalavras = ePalavra.filter(Boolean).length;
  const ocultasDepois: number[] = [];
  let restantes = totalPalavras;
  for (const p of ePalavra) {
    if (p) restantes -= 1;
    ocultasDepois.push(restantes);
  }
  for (let mostrados = matches.length - 1; mostrados > 0; mostrados -= 1) {
    if (!ePalavra[mostrados - 1]) continue;
    const m = matches[mostrados - 1];
    const fim = (m.index ?? 0) + m[0].length;
    const inicio = texto.slice(0, fim);
    const exibido = inicio + sufixoPalavrasOcultas(ocultasDepois[mostrados - 1]);
    if (exibido.length <= limite) return exibido;
  }
  const sufixo = sufixoPalavrasOcultas(totalPalavras);
  const inicio = texto.slice(0, Math.max(1, limite - sufixo.length)).trimEnd();
  return inicio + sufixo;
}

export function mapaExibicao(nomes: string[], limite: number): Array<{ exibido: string; completo: string }> {
  const usados = new Set<string>();
  const lista: Array<{ exibido: string; completo: string }> = [];
  for (const nome of nomes) {
    const base = nomeExibicao(nome, limite);
    if (!usados.has(base)) {
      usados.add(base);
      lista.push({ exibido: base, completo: nome });
      continue;
    }
    let numero = 2;
    while (true) {
      const marca = ` (${numero})`;
      const achou = base.match(/( \+\d+| …)$/);
      let candidato = '';
      if (achou && achou.index !== undefined) {
        const inicio = base.slice(0, achou.index);
        const sufixo = achou[1];
        const corte = Math.max(1, limite - sufixo.length - marca.length);
        candidato = inicio.slice(0, corte).trimEnd() + sufixo + marca;
      } else {
        candidato = base.slice(0, Math.max(1, limite - marca.length)).trimEnd() + marca;
      }
      if (!usados.has(candidato)) {
        usados.add(candidato);
        lista.push({ exibido: candidato, completo: nome });
        break;
      }
      numero += 1;
    }
  }
  return lista;
}

export function formatarNumeroBr(valor: number, casas = 2): string {
  const fixed = valor.toFixed(casas).replace(/\.?0+$/, '');
  return fixed.replace('.', ',');
}

export function clampPercent(valor: number, fallback = 12.5): number {
  if (!Number.isFinite(valor)) return fallback;
  return Math.max(CPU_MIN_PERCENT, Math.min(CPU_MAX_PERCENT, valor));
}

export function parsePercent(texto: string, fallback = 12.5): number {
  const limpo = texto.trim().replace(',', '.');
  if (limpo === '' || limpo === '.') return fallback;
  const num = Number(limpo);
  if (!Number.isFinite(num)) return fallback;
  return clampPercent(num, fallback);
}

export function tetoEfetivoPercent(percentEscolhido: number): number {
  const escolhido = clampPercent(percentEscolhido);
  const efetivo = escolhido * (1 - CPU_COMPENSACAO);
  const piso = Math.min(escolhido, CPU_TETO_EFETIVO_PISO);
  return Math.max(piso, efetivo);
}

export function entradaInteiraValida(texto: string, maximo?: number): boolean {
  if (texto === '') return true;
  if (!/^[0-9]+$/.test(texto)) return false;
  if (maximo !== undefined && Number(texto) > maximo) return false;
  return true;
}

export function entradaDecimalValida(texto: string): boolean {
  if (texto === '') return true;
  return /^(?:[0-9]+(?:[,.][0-9]*)?|[,.][0-9]*)$/.test(texto);
}

export function entradaTextoValida(texto: string): boolean {
  for (let i = 0; i < texto.length; i += 1) {
    const code = texto.charCodeAt(i);
    if (code < 32 || code === 127) return false;
  }
  return true;
}

export function opcoesNucleosFundo(fisicos: number): number[] {
  if (fisicos <= 1) return [1];
  return Array.from({ length: fisicos - 1 }, (_, i) => i + 1);
}

export function posicaoNaAba(
  itens: Array<{tab: string}>,
  indice: number,
): {pos: number; total: number} {
  const aba = itens[indice].tab;
  const daAba = itens.map((it, i) => (it.tab === aba ? i : -1)).filter((i) => i >= 0);
  return {pos: daAba.indexOf(indice) + 1, total: daAba.length};
}

export function pularAbaAssistente(
  itens: Array<{tab: string}>,
  indice: number,
): number | null {
  const abaAtual = itens[indice]?.tab;
  for (let i = indice + 1; i < itens.length; i += 1) {
    if (itens[i].tab !== abaAtual) return i;
  }
  return null;
}

// ---- Aplicativos do snapshot do back end ----
export interface AppHelper {
  lower: string;
  name: string;
  memoryMb: number;
  checked: boolean;
  locked: boolean;
}

export interface AppGroup {
  lower: string;
  name: string;
  memoryMb: number;
  checked: boolean;
  locked: boolean;
  isWebview: boolean;
  owner: string | null;
  orphan: boolean;
  helpers: AppHelper[];
  // Campos de exibição opcionais, se o back end mandar:
  publisher?: string;
  parts?: number;
  hasWindow?: boolean;
}

/**
 * Ajudantes travados (vão junto com o principal): o back end já marca
 * `locked` em cada grupo/ajudante do snapshot; aqui só coletamos.
 */
export function ajudantesTravados(groups: AppGroup[]): Set<string> {
  const travados = new Set<string>();
  for (const group of groups) {
    if (group.locked) travados.add(group.lower);
    for (const helper of group.helpers ?? []) {
      if (helper.locked) travados.add(helper.lower);
    }
  }
  return travados;
}
