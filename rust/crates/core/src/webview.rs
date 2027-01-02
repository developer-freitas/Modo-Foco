//! WebView2 por dono: nunca item solto, nunca fechar com dono
//! vivo e desmarcado, na duvida o grupo nem aparece.
use crate::catalog::{is_closeable_name, is_nao_oferecer, nao_fecha};
use crate::identidade::identidade_forte;
use crate::data::*;
use crate::types::{Grupo, Processo};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const WEBVIEW_EXE: &str = "msedgewebview2.exe";
pub fn webview_key(owner: Option<&str>) -> String {
    format!("webview2:{}", owner.filter(|o| !o.is_empty()).unwrap_or("orfa"))
}
/// Chave da árvore órfã de um dono conhecido: separada da árvore
/// viva do mesmo dono, para órfã nunca fundir com viva (fechar a
/// órfã não pode fechar a do dono aberto, e vice-versa).
pub fn webview_orfa_key(owner: &str) -> String {
    if owner.is_empty() {
        webview_key(None)
    } else {
        format!("webview2-orfa:{owner}")
    }
}
/// Dono que pode aparecer: conhecido/aviso forte, nunca protegido
/// nem renascente (WebView2 do Windows/pesquisa é invisível).
fn dono_pode_aparecer(owner: &str) -> bool {
    !owner.is_empty()
        && is_closeable_name(owner)
        && !nao_fecha(owner)
        && !is_nao_oferecer(owner)
}
fn normalizar_dono(nome: &str) -> String {
    let base = nome.replace('/', "\\").rsplit('\\').next().unwrap_or("").to_lowercase();
    WEBVIEW_OWNER_ALIASES.iter().find(|(k, _)| *k == base).map(|(_, v)| v.to_string()).unwrap_or(base)
}
/// Posição (byte) de um padrão ASCII sem diferenciar caixa,
/// procurando no texto original: posição achada na minúscula
/// desloca quando um caractere muda de tamanho ao baixar a
/// caixa (İ vira dois caracteres) e fatiar o original quebrava.
fn busca_ascii_insensivel(texto: &str, padrao: &str) -> Option<usize> {
    let t = texto.as_bytes();
    let p = padrao.as_bytes();
    if p.is_empty() || t.len() < p.len() {
        return None;
    }
    (0..=t.len() - p.len()).find(|&i| {
        t[i..i + p.len()]
            .iter()
            .zip(p)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}
pub fn dono_declarado(command_line: &str) -> String {
    let Some(pos) = busca_ascii_insensivel(command_line, "--webview-exe-name") else {
        return String::new();
    };
    let resto = &command_line[pos + "--webview-exe-name".len()..];
    let resto = resto.trim_start_matches(['=', ' ', '"']);
    let nome: String = resto.chars().take_while(|c| *c != '"' && !c.is_whitespace()).collect();
    normalizar_dono(&nome)
}
pub fn data_dir(command_line: &str) -> String {
    let Some(pos) = busca_ascii_insensivel(command_line, "--user-data-dir=") else {
        return String::new();
    };
    let resto = &command_line[pos + "--user-data-dir=".len()..];
    if let Some(sem_aspas) = resto.strip_prefix('"') {
        return sem_aspas.split('"').next().unwrap_or("").trim().to_lowercase();
    }
    // sem aspas, pasta pode ter espaco: ate o proximo --argumento
    let mut fim = resto.len();
    let bytes = resto.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i] == b' ' && bytes[i + 1] == b'-' && bytes[i + 2] == b'-' && bytes[i + 3].is_ascii_alphanumeric() {
            fim = i; break;
        }
        i += 1;
    }
    resto[..fim].trim().to_lowercase()
}
fn dono_da_pasta(data_dir: &str, candidatos: &BTreeSet<String>) -> String {
    if data_dir.is_empty() { return String::new(); }
    let componentes: Vec<String> = data_dir.split(['\\', '/']).filter(|c| !c.is_empty())
        .map(|c| c.chars().filter(|ch| ch.is_ascii_alphanumeric()).collect()).collect();
    let mut casados: BTreeSet<String> = BTreeSet::new();
    for lower in candidatos {
        if let Some((_, tokens)) = WEBVIEW_DATA_DIR_TOKENS.iter().find(|(k, _)| k == lower) {
            // Token é componente inteiro da pasta, não substring:
            // "meudiscordfalso" não prova dono Discord.
            if componentes.iter().any(|comp| {
                tokens.iter().any(|t| {
                    comp == t
                        || comp.strip_prefix(t).map(|resto| {
                            matches!(resto, "webview" | "ebwebview")
                        }).unwrap_or(false)
                })
            }) {
                casados.insert(lower.clone());
            }
        }
    }
    if casados.len() > 1 {
        let nomes: BTreeSet<&str> = casados.iter().map(|c| nome_dono(c)).collect();
        if nomes.len() == 1 {
            let rodando: Vec<&String> = casados.iter().filter(|c| candidatos.contains(*c)).collect();
            return rodando.first().map(|s| s.to_string()).unwrap_or_else(|| casados.iter().next().unwrap().clone());
        }
        return String::new();
    }
    casados.into_iter().next().unwrap_or_default()
}
/// Executável do runtime WebView2 de verdade mora na pasta do
/// EdgeWebView. Cópia solta em outra pasta com linha de comando
/// forjada não ganha prova de órfã.
fn runtime_webview_plausivel(path: &str) -> bool {
    // Ancorado na raiz de instalação de verdade:
    // X:\Program Files[(x86)]\Microsoft\EdgeWebView\Application\<versão>\msedgewebview2.exe
    // Pasta do usuário com esse caminho dentro não é runtime.
    let caminho = path.replace('/', "\\").to_lowercase();
    let caminho = caminho.strip_prefix("\\\\?\\").unwrap_or(&caminho);
    let c: Vec<&str> = caminho.split('\\').filter(|x| !x.is_empty()).collect();
    c.len() >= 7
        && c[0].len() == 2
        && c[0].as_bytes()[0].is_ascii_alphabetic()
        && c[0].ends_with(':')
        && matches!(c[1], "program files" | "program files (x86)")
        && c[2] == "microsoft"
        && c[3] == "edgewebview"
        && c[4] == "application"
        && *c.last().unwrap() == WEBVIEW_EXE
}
fn nome_dono(owner: &str) -> &str {
    WEBVIEW_OWNER_NAMES.iter().find(|(k, _)| *k == owner).map(|(_, v)| *v).unwrap_or(owner)
}

#[derive(Debug, Clone)]
pub struct AnaliseWebview {
    pub root_pid: u32,
    pub members: Vec<Processo>,
    pub owner: String,
    pub orphan: bool,
    pub visible: bool,
    pub motivo: String,
    pub memory: u64,
    pub pids: Vec<u32>,
}

pub fn webview_analise(processes: &[Processo]) -> Vec<AnaliseWebview> {
    let by_pid: HashMap<u32, &Processo> = processes.iter().map(|p| (p.pid, p)).collect();
    // Dono vivo só conta com identidade forte: nome conhecido
    // rodando como serviço/sessão 0 não é o aplicativo da pessoa.
    let running: BTreeSet<String> = processes
        .iter()
        .filter(|p| identidade_forte(p))
        .map(|p| p.lower.clone())
        .collect();
    let root_of = |proc: &Processo| -> u32 {
        let mut seen = BTreeSet::new();
        let mut atual = proc;
        loop {
            match by_pid.get(&atual.parent) {
                Some(pai)
                    if pai.lower == WEBVIEW_EXE
                        && !seen.contains(&pai.pid)
                        && Processo::pai_valido(pai, atual) =>
                {
                    seen.insert(atual.pid);
                    atual = pai;
                }
                _ => return atual.pid,
            }
        }
    };
    let mut trees: BTreeMap<u32, Vec<Processo>> = BTreeMap::new();
    for proc in processes.iter().filter(|p| p.lower == WEBVIEW_EXE) {
        trees.entry(root_of(proc)).or_default().push(proc.clone());
    }
    let todos_tokens: BTreeSet<String> =
        WEBVIEW_DATA_DIR_TOKENS.iter().map(|(k, _)| k.to_string()).collect();
    let mut analises = Vec::new();
    for (root_pid, members) in trees {
        let root = by_pid[&root_pid];
        let parent = by_pid.get(&root.parent).copied();
        // Membros sem identidade forte não entram no grupo que pode
        // fechar; raiz fraca torna a árvore inteira invisível.
        let membros_fortes: Vec<Processo> =
            members.iter().filter(|m| identidade_forte(m)).cloned().collect();
        let raiz_forte = identidade_forte(root);
        // Declarado e pasta só da raiz da árvore: ajudante com
        // linha de comando de outro dono não nomeia a árvore.
        let declared = dono_declarado(&root.command_line);
        let dir = data_dir(&root.command_line);
        // Sinais de dono, cada um fraco sozinho:
        // - pai direto é o dono;
        // - dono declarado na linha de comando;
        // - pasta de dados com token do dono;
        // - ancestral dono (com ajudante no meio).
        // Prova forte = pai direto dono, ou dois sinais concordando.
        // Parentesco só com pai criado antes do filho, em cada
        // degrau: pid reusado não vira dono nem ancestral.
        let parent = parent.filter(|p| Processo::pai_valido(p, root));
        let pai_direto = parent
            .filter(|p| dono_pode_aparecer(&p.lower) && identidade_forte(p))
            .map(|p| p.lower.clone())
            .unwrap_or_default();
        let mut ancestral = String::new();
        let mut ancestral_protegido = false;
        let mut ancestral_chrome = false;
        let mut atual = parent;
        let mut seen = BTreeSet::new();
        while let Some(proc) = atual {
            if !seen.insert(proc.pid) { break; }
            if nao_fecha(&proc.lower) || is_nao_oferecer(&proc.lower) {
                ancestral_protegido = true;
            }
            if proc.lower == "chrome.exe" {
                ancestral_chrome = true;
            }
            if ancestral.is_empty()
                && dono_pode_aparecer(&proc.lower)
                && identidade_forte(proc)
            {
                ancestral = proc.lower.clone();
            }
            let proximo = by_pid.get(&proc.parent).copied();
            atual = proximo.filter(|p| Processo::pai_valido(p, proc));
        }
        let pai_protegido = ancestral_protegido;
        let pai_chrome = ancestral_chrome;
        let dono_pasta = dono_da_pasta(&dir, &todos_tokens);
        let declarado_ok = dono_pode_aparecer(&declared);
        let pasta_ok = dono_pode_aparecer(&dono_pasta);
        // Candidatos com contagem de sinais concordantes.
        let mut sinais: BTreeMap<String, usize> = BTreeMap::new();
        if !pai_direto.is_empty() { *sinais.entry(pai_direto.clone()).or_default() += 2; }
        // Declarado e pasta vêm da mesma linha de comando: são
        // uma fonte só, não duas provas independentes. Concordando
        // entre si e com o runtime real no caminho do executável,
        // aí sim são duas fontes.
        if declarado_ok && pasta_ok && declared == dono_pasta {
            let mut pontos = 1;
            if runtime_webview_plausivel(&root.path) {
                pontos += 1;
            }
            *sinais.entry(declared.clone()).or_default() += pontos;
        } else {
            if declarado_ok { *sinais.entry(declared.clone()).or_default() += 1; }
            if pasta_ok { *sinais.entry(dono_pasta.clone()).or_default() += 1; }
        }
        if !ancestral.is_empty() && ancestral != pai_direto {
            *sinais.entry(ancestral.clone()).or_default() += 1;
        }
        // Nomes de exibição iguais (muse.exe/muse.root.exe) são o
        // mesmo dono: soma os sinais no nome que está rodando, ou
        // no pai direto, sem virar conflito.
        let mut fortes: Vec<String> = sinais
            .iter()
            .filter(|(_, n)| **n >= 2)
            .map(|(dono, _)| dono.clone())
            .collect();
        if fortes.len() > 1 {
            let nomes: BTreeSet<&str> = fortes.iter().map(|d| nome_dono(d)).collect();
            if nomes.len() == 1 {
                let escolhido = if !pai_direto.is_empty() {
                    pai_direto.clone()
                } else if let Some(vivo) = fortes.iter().find(|d| running.contains(*d)) {
                    vivo.clone()
                } else {
                    fortes[0].clone()
                };
                fortes = vec![escolhido];
            }
        }
        let (owner, orphan, visible, motivo);
        if !raiz_forte || membros_fortes.is_empty() {
            owner = String::new(); orphan = false; visible = false;
            motivo = "WebView2 sem identidade conferida".to_string();
        } else if pai_chrome {
            // Chrome em qualquer nível da árvore: não usa WebView2.
            owner = String::new(); orphan = false; visible = false;
            motivo = "Chrome nao usa WebView2".to_string();
        } else if pai_protegido {
            // Ancestral protegido/renascente em qualquer nível
            // (não só pai direto): árvore do Windows, invisível,
            // mesmo com dono declarado concordando.
            owner = String::new(); orphan = false; visible = false;
            motivo = "dono e do Windows".to_string();
        } else if (!declared.is_empty() && !declarado_ok)
            || (!dono_pasta.is_empty() && !pasta_ok)
        {
            // Dono declarado/pasta apontando protegido, renascente
            // ou desconhecido: invisível, nunca órfã visível.
            owner = String::new(); orphan = false; visible = false;
            motivo = "dono protegido ou desconhecido".to_string();
        } else if fortes.len() == 1 {
            let dono = fortes.into_iter().next().unwrap();
            if running.contains(&dono) {
                if pai_direto == dono || ancestral == dono {
                    owner = dono; orphan = false; visible = true;
                    motivo = "dono conhecido rodando, prova forte".to_string();
                } else {
                    // Declarado + pasta concordam, mas o dono vivo
                    // não é pai nem ancestral: árvore solta com dono
                    // vivo pode ser painel dele; na dúvida invisível.
                    owner = String::new(); orphan = false; visible = false;
                    motivo = "dono vivo sem parentesco com a árvore".to_string();
                }
            } else if pai_direto.is_empty() && ancestral.is_empty() {
                owner = dono; orphan = true; visible = true;
                motivo = "orfao, sem dono vivo, prova forte".to_string();
            } else {
                owner = String::new(); orphan = false; visible = false;
                motivo = "parentesco sem dono vivo conferido".to_string();
            }
        } else if fortes.len() > 1 {
            owner = String::new(); orphan = false; visible = false;
            motivo = "conflito entre sinais de dono".to_string();
        } else if pai_protegido {
            owner = String::new(); orphan = false; visible = false;
            motivo = "dono e do Windows".to_string();
        } else {
            owner = String::new(); orphan = false; visible = false;
            motivo = "dono desconhecido ou prova fraca".to_string();
        }
        let memory = membros_fortes
            .iter()
            .map(|m| m.memory)
            .fold(0u64, |a, b| a.saturating_add(b));
        let pids = membros_fortes.iter().map(|m| m.pid).collect();
        analises.push(AnaliseWebview {
            root_pid,
            members: membros_fortes,
            owner,
            orphan,
            visible,
            motivo,
            memory,
            pids,
        });
    }
    analises
}

pub fn webview_groups(processes: &[Processo]) -> Vec<Grupo> {
    let por_pid: HashMap<u32, &Processo> =
        processes.iter().map(|p| (p.pid, p)).collect();
    // Uma árvore, um grupo: cópias do mesmo dono não fundem.
    // A marcação continua pela chave do dono (`lower`); a
    // `chave` do grupo carrega a raiz para separar as cópias.
    let mut groups: Vec<Grupo> = Vec::new();
    for analise in webview_analise(processes) {
        if !analise.visible { continue; }
        let owner = analise.owner.clone();
        let key = if analise.orphan {
            webview_orfa_key(&owner)
        } else {
            webview_key(if owner.is_empty() { None } else { Some(&owner) })
        };
        let rotulo_dono = if owner.is_empty() { String::new() }
            else { nome_dono(&owner).to_string() };
        let label = if analise.orphan {
            if owner.is_empty() { "WebView2 sem aplicativo principal".to_string() }
            else { format!("WebView2 do {rotulo_dono} (aplicativo fechado)") }
        } else {
            format!("WebView2 do {rotulo_dono}")
        };
        let mut group = Grupo {
            name: label,
            chave: format!("{key}|{}", analise.root_pid),
            lower: key,
            is_webview: true,
            owner: owner.clone(),
            orphan: analise.orphan,
            path: por_pid
                .get(&analise.root_pid)
                .map(|r| r.path.clone())
                .unwrap_or_default(),
            ..Default::default()
        };
        for member in &analise.members {
            group.pids.push(member.pid);
            group.identidades.push(member.identidade());
            group.parents.push(member.parent);
            group.parents_criados.push(
                por_pid
                    .get(&member.parent)
                    .filter(|pai| Processo::pai_valido(pai, member))
                    .and_then(|pai| pai.criado_em),
            );
            group.memory = group.memory.saturating_add(member.memory);
        }
        groups.push(group);
    }
    groups
}

/// Dono permitido puxa o WebView2; WebView2 permitido puxa o dono.
/// Sem cadeia transitiva.
pub fn expand_webview_allowed(allowed: &BTreeSet<String>, groups: &[Grupo]) -> BTreeSet<String> {
    let mut result = allowed.clone();
    for group in groups {
        if !group.is_webview || group.orphan { continue; }
        if result.contains(&group.owner) || result.contains(&group.lower) {
            result.insert(group.lower.clone());
            if !group.owner.is_empty() { result.insert(group.owner.clone()); }
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn proc(pid: u32, parent: u32, name: &str) -> Processo { Processo::de_usuario(pid, parent, name) }
    #[test] fn dono_vivo_aparece_orfao_fecha_sozinho() {
        let mut wv = proc(2, 1, "msedgewebview2.exe");
        wv.command_line = "--webview-exe-name=ms-teams.exe --user-data-dir=\"C:\\\\x\\\\EBWebView\"".into();
        let groups = webview_groups(&[proc(1, 0, "ms-teams.exe"), wv]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].owner, "ms-teams.exe");
        assert!(!groups[0].orphan);
        // pai morto: orfao
        let mut wv2 = proc(5, 999, "msedgewebview2.exe");
        wv2.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        wv2.command_line = "--webview-exe-name=discord.exe --user-data-dir=C:\\Users\\x\\AppData\\Roaming\\discord".into();
        let groups = webview_groups(&[wv2]);
        assert_eq!(groups.len(), 1);
        assert!(groups[0].orphan);
    }
    #[test] fn orfa_nao_funde_com_viva_do_mesmo_dono() {
        // Árvore viva do Discord (pai direto) + árvore órfã com
        // prova forte (declarado + pasta) mas dono... aqui o dono
        // está vivo, então a solta nem aparece; sem o dono, a órfã
        // aparece com chave própria, separada da viva.
        let mut viva = proc(2, 1, "msedgewebview2.exe");
        viva.command_line = "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        let mut solta = proc(5, 999, "msedgewebview2.exe");
        solta.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        solta.command_line = "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        let groups = webview_groups(&[proc(1, 0, "discord.exe"), viva.clone(), solta.clone()]);
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert_eq!(groups[0].lower, "webview2:discord.exe");
        assert_eq!(groups[0].pids, [2]);
        // Dono fechou: só a órfã, com chave separada.
        let groups = webview_groups(&[solta]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].lower, "webview2-orfa:discord.exe");
        assert!(groups[0].orphan);
    }
    #[test] fn prova_fraca_e_dono_protegido_nao_aparecem() {
        // Só declarado, sem pai nem pasta: não crava dono.
        let mut wv = proc(5, 999, "msedgewebview2.exe");
        wv.command_line = "--webview-exe-name=discord.exe".into();
        assert!(webview_groups(&[wv]).is_empty());
        // Pai ausente + dono declarado protegido: invisível, não
        // órfã visível que a limpeza fecharia em ciclo.
        let mut wv = proc(5, 999, "msedgewebview2.exe");
        wv.command_line = "--webview-exe-name=explorer.exe --user-data-dir=C:\\x\\discord".into();
        assert!(webview_groups(&[wv]).is_empty());
        let mut wv = proc(5, 999, "msedgewebview2.exe");
        wv.command_line = "--webview-exe-name=searchhost.exe".into();
        assert!(webview_groups(&[wv]).is_empty());
        // Ancestral conhecido qualquer, sem outro sinal: fraco.
        let mut wv = proc(3, 2, "msedgewebview2.exe");
        wv.command_line = String::new();
        let ajudante = proc(2, 1, "programa-estranho.exe");
        assert!(webview_groups(&[proc(1, 0, "discord.exe"), ajudante, wv]).is_empty());
    }
    #[test] fn dono_incerto_nao_aparece_generico() {
        // Pai desconhecido vivo, sem dono declarado: nem aparece.
        // Nunca vira "msedgewebview2.exe" solto fechável.
        let wv = proc(2, 1, "msedgewebview2.exe");
        assert!(webview_groups(&[proc(1, 0, "programa-estranho.exe"), wv]).is_empty());
        // Dono do Windows (Widgets/pesquisa): nem aparece.
        let wv = proc(2, 1, "msedgewebview2.exe");
        assert!(webview_groups(&[proc(1, 0, "shellexperiencehost.exe"), wv]).is_empty());
    }
    #[test] fn chrome_nao_usa_webview() {
        let wv = proc(2, 1, "msedgewebview2.exe");
        assert!(webview_groups(&[proc(1, 0, "chrome.exe"), wv]).is_empty());
    }
    #[test] fn orfa_forjada_nao_aparece() {
        // Declarado + pasta na mesma linha de comando, executável
        // fora do runtime real: prova forjável, não aparece.
        let mut wv = proc(5, 999, "msedgewebview2.exe");
        wv.path = "C:\\Users\\x\\Downloads\\msedgewebview2.exe".into();
        wv.command_line = "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        assert!(webview_groups(&[wv]).is_empty());
        // Token como substring de outra pasta também não prova.
        let mut wv = proc(5, 999, "msedgewebview2.exe");
        wv.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        wv.command_line = "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\meudiscordfalso".into();
        assert!(webview_groups(&[wv]).is_empty());
    }

}

#[cfg(test)]
mod tests_auditoria {
    use super::*;
    fn proc(pid: u32, parent: u32, name: &str) -> Processo {
        Processo::de_usuario(pid, parent, name)
    }
    fn orfa(pid: u32, parent: u32) -> Processo {
        let mut wv = proc(pid, parent, "msedgewebview2.exe");
        wv.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        wv.command_line =
            "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        wv
    }
    #[test]
    fn ancestral_protegido_ou_chrome_qualquer_nivel_invisivel() {
        // Ajudante no meio, Explorer acima: árvore do Windows.
        let procs = vec![
            proc(1, 0, "explorer.exe"),
            proc(2, 1, "ajudante.exe"),
            orfa(3, 2),
            proc(4, 0, "discord.exe"),
        ];
        assert!(webview_groups(&procs).is_empty(), "{:?}", webview_groups(&procs));
        // Chrome acima do ajudante também.
        let procs = vec![
            proc(1, 0, "chrome.exe"),
            proc(2, 1, "ajudante.exe"),
            orfa(3, 2),
        ];
        assert!(webview_groups(&procs).is_empty());
    }
    #[test]
    fn runtime_em_pasta_do_usuario_nao_prova_orfa() {
        let mut wv = orfa(5, 999);
        wv.path = "C:\\Users\\x\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        assert!(webview_groups(&[wv]).is_empty());
        let mut wv = orfa(5, 999);
        wv.path = "C:\\Users\\x\\Program Files\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        assert!(webview_groups(&[wv]).is_empty());
    }
    #[test]
    fn declarado_de_ajudante_nao_nomeia_arvore() {
        // Raiz sem declaração; ajudante declara Discord + pasta.
        let mut raiz = proc(2, 999, "msedgewebview2.exe");
        raiz.path = "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\1\\msedgewebview2.exe".into();
        let mut ajudante = orfa(3, 2);
        ajudante.command_line =
            "--webview-exe-name=discord.exe --user-data-dir=C:\\x\\discord".into();
        assert!(webview_groups(&[raiz, ajudante]).is_empty());
    }
    #[test]
    fn copias_do_mesmo_dono_grupos_separados() {
        let procs = vec![proc(1, 0, "discord.exe"), orfa(2, 1), orfa(3, 1)];
        let groups = webview_groups(&procs);
        assert_eq!(groups.len(), 2, "{groups:?}");
        assert!(groups.iter().all(|g| g.lower == "webview2:discord.exe"));
        assert_ne!(groups[0].chave, groups[1].chave);
        assert!(groups.iter().all(|g| !g.chave.is_empty()));
    }
    #[test]
    fn dono_declarado_com_caractere_que_muda_de_tamanho() {
        // İ baixa para dois caracteres: posição da minúscula não
        // pode fatiar o original.
        assert_eq!(
            dono_declarado("İİ --webview-exe-name=discord.exe"),
            "discord.exe"
        );
        assert_eq!(
            data_dir("İ --user-data-dir=C:\\x\\discord --outro"),
            "c:\\x\\discord"
        );
    }
    #[test]
    fn pai_reusado_nao_vira_dono() {
        let mut discord = proc(1, 0, "discord.exe");
        discord.criado_em = Some(9_999_999);
        let mut wv = proc(2, 1, "msedgewebview2.exe");
        wv.criado_em = Some(100);
        assert!(webview_groups(&[discord, wv]).is_empty());
    }
}
