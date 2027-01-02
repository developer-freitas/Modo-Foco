use crate::catalog::{aviso_forte, is_nao_oferecer, nao_fecha, pode_fechar_conhecido_com_pai, with_dependencies};
use crate::identidade::identidade_forte;
use crate::data::{FUNDO_SEM_TELA, GENERIC_FOLDERS};
use crate::types::{Filho, Grupo, Processo};
use crate::webview::{webview_groups, WEBVIEW_EXE};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub fn group_apps(processes: &[Processo], windows: &HashSet<u32>, meu_pid: u32, pai_pid: u32) -> Vec<Grupo> {
    group_apps_com_pai(processes, windows, meu_pid, pai_pid, None)
}
/// Igual a [`group_apps`], com a identidade de quem abriu o Modo
/// Foco capturada na abertura: pid do pai reusado por estranho
/// não protege o estranho do fechamento (ele aparece no grupo).
pub fn group_apps_com_pai(
    processes: &[Processo],
    windows: &HashSet<u32>,
    meu_pid: u32,
    pai_pid: u32,
    pai_identidade: Option<&crate::types::IdentidadeProcesso>,
) -> Vec<Grupo> {
    // Cópias do mesmo executável em pastas diferentes são grupos
    // separados: fundir escondia uma cópia atrás da outra e a
    // confirmação fechava caminho que a pessoa não viu.
    let por_pid: HashMap<u32, &Processo> = processes.iter().map(|p| (p.pid, p)).collect();
    let mut groups: BTreeMap<String, Grupo> = BTreeMap::new();
    for proc in processes {
        if !pode_fechar_conhecido_com_pai(proc, meu_pid, pai_pid, pai_identidade) { continue; }
        let chave = format!("{}|{}", proc.lower, folder(&proc.path));
        let group = groups.entry(chave.clone()).or_insert_with(|| Grupo {
            name: proc.name.clone(), lower: proc.lower.clone(), chave,
            path: proc.path.clone(), ..Default::default()
        });
        group.pids.push(proc.pid);
        group.identidades.push(proc.identidade());
        group.parents.push(proc.parent);
        group.parents_criados.push(
            por_pid
                .get(&proc.parent)
                .filter(|pai| Processo::pai_valido(pai, proc))
                .and_then(|pai| pai.criado_em),
        );
        group.memory = group.memory.saturating_add(proc.memory);
        if windows.contains(&proc.pid) { group.has_window = true; }
        if group.path.is_empty() && !proc.path.is_empty() { group.path = proc.path.clone(); }
    }
    for group in groups.values_mut() {
        let mut filhos: BTreeMap<String, Filho> = BTreeMap::new();
        for pid in &group.pids {
            for proc in processes {
                if proc.parent != *pid { continue; }
                // Pai morto com pid reusado não é família: o pai
                // na foto tem que ter nascido antes do filho.
                let Some(pai) = por_pid.get(pid) else { continue };
                if !Processo::pai_valido(pai, proc) { continue; }
                if proc.lower == group.lower || proc.lower == WEBVIEW_EXE { continue; }
                if nao_fecha(&proc.lower) || is_nao_oferecer(&proc.lower) { continue; }
                if !identidade_forte(proc) { continue; }
                let filho = filhos.entry(proc.lower.clone()).or_insert_with(|| Filho {
                    name: proc.name.clone(), lower: proc.lower.clone(), ..Default::default()
                });
                filho.pids.push(proc.pid);
                filho.memory = filho.memory.saturating_add(proc.memory);
            }
        }
        let mut lista: Vec<Filho> = filhos.into_values().collect();
        lista.sort_by(|a, b| b.memory.cmp(&a.memory));
        group.filhos = lista;
    }
    let mut result: Vec<Grupo> = groups.into_values().collect();
    // WebView2 de quem abriu o Modo Foco não aparece para
    // fechar junto: dono é o pai, com parentesco conferido
    // (pid + criação), não só o nome do dono.
    result.extend(webview_groups(processes).into_iter().filter(|grupo| {
        !grupo.parents.iter().enumerate().any(|(i, pai)| {
            *pai == pai_pid
                && pai_pid != 0
                && match (pai_identidade, grupo.parents_criados.get(i).copied().flatten()) {
                    (Some(identidade), Some(criado)) => {
                        identidade.criado_em == Some(criado)
                            && identidade.lower == grupo.owner
                    }
                    (None, _) => true,
                    _ => false,
                }
        })
    }));
    result.sort_by(|a, b| b.memory.cmp(&a.memory));
    result
}

fn folder(path: &str) -> String {
    let p = path.replace('/', "\\").to_lowercase();
    match p.rfind('\\') { Some(i) => p[..i].to_string(), None => String::new() }
}
/// Pasta específica de um aplicativo: profunda o bastante e com
/// nome próprio. Pasta genérica (Program Files, AppData, bin,
/// x64...) ou rasa demais não prova família nenhuma.
fn pasta_especifica(pasta: &str) -> bool {
    if pasta.is_empty() {
        return false;
    }
    let componentes: Vec<&str> = pasta.split('\\').filter(|c| !c.is_empty()).collect();
    if componentes.len() < 3 {
        return false;
    }
    let ultimo = componentes[componentes.len() - 1];
    !GENERIC_FOLDERS.contains(&ultimo)
        && !matches!(
            ultimo,
            "bin" | "binaries" | "win64" | "win32" | "x64" | "x86" | "common"
                | "steamapps" | "release" | "shipping" | "engine" | "system"
                | "programs" | "apps" | "games" | "jogos"
        )
}

pub fn related_apps(lower: &str, groups: &[Grupo]) -> BTreeSet<String> {
    let copias: Vec<&Grupo> = groups.iter().filter(|g| g.lower == lower).collect();
    if copias.is_empty() { return BTreeSet::new() };
    // pid -> criação, dos dois lados: pai só conta se nasceu
    // antes do filho (parents_criados guarda a criação do pai
    // conferida na foto; sem ela, parentesco não está provado).
    let criacao = |g: &Grupo, pid: u32| -> Option<u64> {
        g.identidades.iter().find(|i| i.pid == pid).and_then(|i| i.criado_em)
    };
    let meu_criado: HashMap<u32, Option<u64>> = copias
        .iter()
        .flat_map(|g| g.pids.iter().map(move |pid| (*pid, criacao(g, *pid))))
        .collect();
    let minhas_pastas: Vec<String> = copias
        .iter()
        .map(|g| folder(&g.path))
        .filter(|p| pasta_especifica(p))
        .collect();
    let mut result = BTreeSet::new();
    for group in groups {
        let other = &group.lower;
        if other == lower { continue; }
        // Família só por pai/filho de verdade ou pasta específica
        // compartilhada. Prefixo de nome não é família: marcar
        // code.exe não arrasta CODESYS/Codex, wire.exe não arrasta
        // wireguard.exe. Pasta compartilhada também não arrasta
        // camada 2 (aviso forte só entra por dependência declarada
        // ou pai/filho, nunca por vizinhança de pasta).
        // Outro é filho meu: pai dele sou eu, criado antes dele.
        let filho_meu = group.parents.iter().enumerate().any(|(i, p)| {
            match (meu_criado.get(p), group.parents_criados.get(i).copied().flatten(),
                   group.identidades.get(i).and_then(|id| id.criado_em)) {
                (Some(Some(meu)), Some(pai_criado), Some(filho_criado)) => {
                    *meu == pai_criado && pai_criado <= filho_criado
                }
                _ => false,
            }
        });
        // Eu sou filho do outro: pai meu é ele, criado antes de mim.
        let pai_meu = copias.iter().any(|copia| {
            copia.parents.iter().enumerate().any(|(i, p)| {
                group.pids.contains(p)
                    && match (criacao(group, *p),
                              copia.parents_criados.get(i).copied().flatten(),
                              copia.identidades.get(i).and_then(|id| id.criado_em)) {
                        (Some(pai_criado), Some(guardado), Some(filho_criado)) => {
                            pai_criado == guardado && pai_criado <= filho_criado
                        }
                        _ => false,
                    }
            })
        });
        let pai_filho = filho_meu || pai_meu;
        let mesma_pasta = minhas_pastas.contains(&folder(&group.path))
            && aviso_forte(other).is_none()
            && !group.is_webview;
        if pai_filho || mesma_pasta {
            result.insert(other.clone());
        }
    }
    result
}
pub fn grupos_que_vao_junto(lower: &str, groups: &[Grupo]) -> Vec<Grupo> {
    let by_lower: HashMap<&str, &Grupo> = groups.iter().map(|g| (g.lower.as_str(), g)).collect();
    if !by_lower.contains_key(lower) { return vec![]; }
    let mut vistos: BTreeSet<String> = [lower.to_string()].into_iter().collect();
    let mut fila = vec![lower.to_string()];
    while let Some(atual) = fila.pop() {
        let mut proximos = with_dependencies([atual.as_str()]);
        proximos.extend(related_apps(&atual, groups));
        if let Some(grupo) = by_lower.get(atual.as_str()) {
            if grupo.is_webview && !grupo.owner.is_empty() { proximos.insert(grupo.owner.clone()); }
        }
        for outro in groups {
            if outro.is_webview && !outro.orphan && outro.owner == atual {
                proximos.insert(outro.lower.clone());
            }
        }
        for proximo in proximos {
            if by_lower.contains_key(proximo.as_str()) && vistos.insert(proximo.clone()) {
                fila.push(proximo);
            }
        }
    }
    groups.iter().filter(|g| vistos.contains(&g.lower) && g.lower != lower).cloned().collect()
}
/// Ajudante de pai marcado: caixinha travada, relacao dirigida.
pub fn ajudantes_travados(groups: &[Grupo], marcados: &BTreeSet<String>) -> BTreeSet<String> {
    let mut travados = BTreeSet::new();
    for pai in marcados {
        for dep in with_dependencies([pai.as_str()]) {
            if dep != *pai { travados.insert(dep); }
        }
    }
    for group in groups {
        if group.is_webview && !group.orphan && marcados.contains(&group.owner) {
            travados.insert(group.lower.clone());
        }
    }
    let presentes: BTreeSet<String> = groups.iter().map(|g| g.lower.clone()).collect();
    travados.intersection(&presentes).cloned().collect()
}
fn partes_abertas(partes: usize) -> String {
    if partes == 1 { "1 parte aberta".to_string() } else { format!("{partes} partes abertas") }
}
pub fn linhas_filhos(group: &Grupo, groups: &[Grupo]) -> Vec<String> {
    let mut linhas = Vec::new();
    let mut mostrados = BTreeSet::new();
    for outro in grupos_que_vao_junto(&group.lower, groups) {
        mostrados.insert(outro.lower.clone());
        linhas.push(format!("\u{21b3} {}  -  {}  -  vai junto ({})",
            outro.name, crate::display::formatar_memoria(outro.memory), partes_abertas(outro.pids.len())));
    }
    for filho in &group.filhos {
        if mostrados.contains(&filho.lower) { continue; }
        linhas.push(format!("\u{21b3} {}  -  {}  -  ajudante: fica aberto junto (clique para marcar também) ({})",
            filho.name, crate::display::formatar_memoria(filho.memory), partes_abertas(filho.pids.len())));
    }
    linhas
}
/// Como relançar depois do foco (regra de Josué, etapa 8):
/// fechou e a configuração manda reabrir, relança sempre.
/// Tinha janela aberta: relança com janela. Não tinha janela
/// (só processo por trás, mesmo aplicativo com tela própria
/// tipo Edge, mesmo importante para a pessoa): relança sem
/// janela, só o processo. Fundo sem tela própria: escondido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoReabrir {
    ComJanela,
    SemJanela,
}

pub fn modo_reabrir(lower: &str, tinha_janela: bool) -> ModoReabrir {
    if tinha_janela && !FUNDO_SEM_TELA.contains(&lower) {
        ModoReabrir::ComJanela
    } else {
        ModoReabrir::SemJanela
    }
}

/// Argumentos conhecidos e seguros para nascer sem janela.
/// Chromium/Edge: --no-startup-window é o modo do "inicialização
/// rápida" do Edge (processo de fundo, sem janela). Steam: -silent.
/// Discord/Spotify: minimizado na bandeja. Sem argumento conhecido,
/// vazio: quem chama lança escondido (SW_HIDE) e vigia a janela nova.
pub fn argumentos_sem_janela(lower: &str) -> &'static str {
    match lower {
        "msedge.exe" | "chrome.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe"
        | "arc.exe" => "--no-startup-window",
        "steam.exe" => "-silent",
        "discord.exe" | "spotify.exe" => "--start-minimized",
        _ => "",
    }
}

/// Casos declarados que fecham mas nao relancam sozinhos:
/// ajudante/atualizador/peca interna volta quando o aplicativo
/// principal abrir, relancar solto criaria processo orfao ou
/// janela de atualizacao do nada. Fechar continua igual; so o
/// relancamento e pulado, e quem chama declara no registro.
pub fn motivo_nao_relancar(lower: &str) -> Option<&'static str> {
    const PECAS: &[&str] = &[
        "helper", "webhelper", "crashpad", "update", "webview", "widget",
        "textinput", "backgroundtask", "feedprovider", "crossdevice",
        "gamebar", "gamingservices",
    ];
    PECAS
        .iter()
        .any(|palavra| lower.contains(palavra))
        .then_some("ajudante, atualizador ou peça interna: volta com o aplicativo principal")
}

pub fn caminhos_para_reabrir<'a>(
    fechados: impl IntoIterator<Item = (&'a str, &'a str, bool)>,
) -> Vec<(&'a str, ModoReabrir)> {
    fechados
        .into_iter()
        .map(|(caminho, lower, tinha_janela)| (caminho, modo_reabrir(lower, tinha_janela)))
        .collect()
}

pub fn reclaimable_mb(groups: &[Grupo], allowed: &BTreeSet<String>) -> f64 {
    // Permitido pode vir pelo nome (vale para todas as cópias) ou
    // pela chave da cópia (`lower|pasta`): cópia permitida pela
    // chave não conta, a outra cópia do mesmo nome conta.
    groups
        .iter()
        .filter(|g| !allowed.contains(&g.lower) && !allowed.contains(&g.chave))
        .map(|g| g.memory)
        .fold(0u64, |a, b| a.saturating_add(b)) as f64
        / (1024.0 * 1024.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ajudante_de_marcado_e_travado() {
        // steamwebhelper é dependência do steam: com o steam marcado
        // e o ajudante desmarcado, ele entra como travado (a tela
        // explica e o clique marca; nunca fica preso sem volta).
        let procs = vec![Processo::de_usuario(10, 0, "steam.exe"), Processo::de_usuario(11, 0, "steamwebhelper.exe")];
        let groups = group_apps(&procs, &HashSet::new(), 1, 2);
        let marcados: BTreeSet<String> = ["steam.exe".to_string()].into_iter().collect();
        let travados = ajudantes_travados(&groups, &marcados);
        assert!(travados.contains("steamwebhelper.exe"));
        assert!(!travados.contains("steam.exe"));
    }
    #[test] fn reabrir_sempre_com_ou_sem_janela() {
        // Com janela -> com janela; sem janela -> sem janela,
        // mesmo Edge/Steam/desconhecido; fundo sem tela -> escondido.
        assert_eq!(modo_reabrir("discord.exe", true), ModoReabrir::ComJanela);
        assert_eq!(modo_reabrir("msedge.exe", false), ModoReabrir::SemJanela);
        assert_eq!(modo_reabrir("steam.exe", false), ModoReabrir::SemJanela);
        assert_eq!(modo_reabrir("desconhecido.exe", false), ModoReabrir::SemJanela);
        assert_eq!(modo_reabrir("figma_agent.exe", false), ModoReabrir::SemJanela);
        assert_eq!(modo_reabrir("jarvispalmas.exe", false), ModoReabrir::SemJanela);
        assert_eq!(modo_reabrir("snap.exe", false), ModoReabrir::SemJanela);
        assert_eq!(modo_reabrir("snap.exe", true), ModoReabrir::SemJanela);
        assert_eq!(argumentos_sem_janela("msedge.exe"), "--no-startup-window");
        assert_eq!(argumentos_sem_janela("steam.exe"), "-silent");
        assert_eq!(argumentos_sem_janela("desconhecido.exe"), "");
        // Declarado: fecha igual, só não relança solto.
        assert!(motivo_nao_relancar("steamwebhelper.exe").is_some());
        assert!(motivo_nao_relancar("meuupdate.exe").is_some());
        assert!(motivo_nao_relancar("discord.exe").is_none());
        assert!(motivo_nao_relancar("snap.exe").is_none());
        let fechados = [
            ("C:\\Edge\\msedge.exe", "msedge.exe", false),
            ("C:\\Discord\\Discord.exe", "discord.exe", true),
            ("C:\\Figma\\figma_agent.exe", "figma_agent.exe", false),
        ];
        assert_eq!(
            caminhos_para_reabrir(fechados),
            vec![
                ("C:\\Edge\\msedge.exe", ModoReabrir::SemJanela),
                ("C:\\Discord\\Discord.exe", ModoReabrir::ComJanela),
                ("C:\\Figma\\figma_agent.exe", ModoReabrir::SemJanela),
            ]
        );
    }
    #[test] fn familia_sem_prefixo_de_nome() {
        // code.exe não arrasta CODESYS/Codex; wire.exe não arrasta
        // wireguard.exe (VPN, aviso forte); teams não arrasta TeamSpeak.
        let mut code = Processo::de_usuario(10, 0, "code.exe");
        code.path = "C:\\Users\\x\\AppData\\Local\\Programs\\Microsoft VS Code\\code.exe".into();
        let mut codesys = Processo::de_usuario(11, 0, "codesys.exe");
        codesys.path = "C:\\Program Files\\CODESYS\\codesys.exe".into();
        let mut codex = Processo::de_usuario(12, 0, "codex.exe");
        codex.path = "C:\\Users\\x\\AppData\\Local\\Codex\\codex.exe".into();
        let mut wire = Processo::de_usuario(13, 0, "wire.exe");
        wire.path = "C:\\Program Files\\Wire\\wire.exe".into();
        let mut wireguard = Processo::de_usuario(14, 0, "wireguard.exe");
        wireguard.path = "C:\\Program Files\\WireGuard\\wireguard.exe".into();
        let mut teams = Processo::de_usuario(15, 0, "teams.exe");
        teams.path = "C:\\Users\\x\\AppData\\Local\\Microsoft\\Teams\\teams.exe".into();
        let mut ts = Processo::de_usuario(16, 0, "teamspeak.exe");
        ts.path = "C:\\Program Files\\TeamSpeak\\teamspeak.exe".into();
        let groups = group_apps(&[code, codesys, codex, wire, wireguard, teams, ts], &HashSet::new(), 1, 2);
        assert!(related_apps("code.exe", &groups).is_empty(), "{:?}", related_apps("code.exe", &groups));
        assert!(related_apps("wire.exe", &groups).is_empty());
        assert!(related_apps("teams.exe", &groups).is_empty());
        let junto = grupos_que_vao_junto("code.exe", &groups);
        assert!(junto.is_empty(), "{junto:?}");
    }
    #[test] fn familia_por_pasta_especifica_e_pai_filho() {
        let mut pai = Processo::de_usuario(10, 0, "steam.exe");
        pai.path = "C:\\Program Files (x86)\\Steam\\steam.exe".into();
        let mut ajudante = Processo::de_usuario(11, 0, "steamwebhelper.exe");
        ajudante.path = "C:\\Program Files (x86)\\Steam\\steamwebhelper.exe".into();
        let mut filho = Processo::de_usuario(12, 10, "discord.exe");
        filho.path = "D:\\Outra\\discord.exe".into();
        // Vizinho de pasta genérica não é família.
        let mut vizinho = Processo::de_usuario(13, 0, "chrome.exe");
        vizinho.path = "C:\\Program Files\\chrome.exe".into();
        let groups = group_apps(&[pai, ajudante, filho, vizinho], &HashSet::new(), 1, 2);
        let familia = related_apps("steam.exe", &groups);
        assert!(familia.contains("steamwebhelper.exe"), "{familia:?}");
        assert!(familia.contains("discord.exe"), "filho de verdade vai junto: {familia:?}");
        assert!(!familia.contains("chrome.exe"));
    }
    #[test] fn conhecido_sem_identidade_nao_aparece() {
        let mut servico = Processo::de_usuario(10, 0, "postgres.exe");
        servico.servico = Some(true);
        let mut sistema = Processo::de_usuario(11, 0, "chrome.exe");
        sistema.session = Some(0);
        sistema.is_system = Some(true);
        let fraco = Processo::novo(12, 0, "discord.exe");
        let bom = Processo::de_usuario(13, 0, "spotify.exe");
        let groups = group_apps(&[servico, sistema, fraco, bom], &HashSet::new(), 1, 2);
        let lowers: Vec<&str> = groups.iter().map(|g| g.lower.as_str()).collect();
        assert_eq!(lowers, ["spotify.exe"]);
        assert_eq!(groups[0].identidades.len(), 1);
        assert_eq!(groups[0].identidades[0].pid, 13);
    }
    #[test] fn desconhecido_nao_aparece() {
        let procs = vec![Processo::de_usuario(10, 0, "chrome.exe"), Processo::de_usuario(11, 0, "servico-estranho.exe")];
        let groups = group_apps(&procs, &HashSet::new(), 1, 2);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].lower, "chrome.exe");
    }
    #[test] fn copias_de_caminhos_diferentes_nao_fundem() {
        let mut a = Processo::de_usuario(10, 0, "chrome.exe");
        a.path = "C:\\Program Files\\Google\\Chrome\\chrome.exe".into();
        let mut b = Processo::de_usuario(11, 0, "chrome.exe");
        b.path = "C:\\Users\\x\\Downloads\\chrome.exe".into();
        let mut c = Processo::de_usuario(12, 10, "chrome.exe");
        c.path = a.path.clone();
        let groups = group_apps(&[a, b, c], &HashSet::new(), 1, 2);
        let chromes: Vec<&Grupo> = groups.iter().filter(|g| g.lower == "chrome.exe").collect();
        assert_eq!(chromes.len(), 2, "{groups:?}");
        assert!(chromes.iter().any(|g| g.pids == [10, 12]));
        assert!(chromes.iter().any(|g| g.pids == [11]));
        assert_ne!(chromes[0].chave, chromes[1].chave);
    }
    #[test] fn familia_nao_pega_downloads_nem_desktop() {
        for pasta in ["C:\\Users\\x\\Downloads", "C:\\Users\\x\\Desktop"] {
            let mut a = Processo::de_usuario(10, 0, "chrome.exe");
            a.path = format!("{pasta}\\chrome.exe");
            let mut b = Processo::de_usuario(11, 0, "discord.exe");
            b.path = format!("{pasta}\\discord.exe");
            let groups = group_apps(&[a, b], &HashSet::new(), 1, 2);
            assert!(related_apps("chrome.exe", &groups).is_empty(),
                "vizinho de {pasta} não é família");
        }
    }

}

#[cfg(test)]
mod tests_auditoria {
    #[test]
    fn pai_reusado_nao_fica_fora_do_grupo() {
        let pai = Processo::de_usuario(7, 0, "chrome.exe");
        let identidade = pai.identidade();
        let mut estranho = pai.clone();
        estranho.criado_em = Some(9_999_999);
        // Pai de verdade: fora do grupo (quem abriu não fecha).
        assert!(group_apps_com_pai(&[pai], &HashSet::new(), 1, 7, Some(&identidade)).is_empty());
        // Pid reusado: estranho aparece como qualquer conhecido.
        let grupos = group_apps_com_pai(&[estranho], &HashSet::new(), 1, 7, Some(&identidade));
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].lower, "chrome.exe");
    }
    use super::*;
    #[test]
    fn familia_pai_morto_pid_reusado_nao_arrasta() {
        // Filho nasceu antes do "pai" atual: o pai de verdade
        // morreu e o pid foi reusado por outro Steam.
        let mut steam = Processo::de_usuario(10, 0, "steam.exe");
        steam.path = "C:\\Program Files (x86)\\Steam\\steam.exe".into();
        steam.criado_em = Some(500);
        let mut discord = Processo::de_usuario(11, 10, "discord.exe");
        discord.path = "D:\\Outra\\discord.exe".into();
        discord.criado_em = Some(100);
        let groups = group_apps(&[steam, discord], &HashSet::new(), 1, 2);
        assert!(
            !related_apps("steam.exe", &groups).contains("discord.exe"),
            "pid reusado não é família"
        );
        let steam_group = groups.iter().find(|g| g.lower == "steam.exe").unwrap();
        assert!(steam_group.filhos.is_empty());
    }
    #[test]
    fn reclaimable_copia_permitida_pela_chave() {
        let mut a = Processo::de_usuario(10, 0, "chrome.exe");
        a.path = "C:\\Program Files\\Google\\Chrome\\chrome.exe".into();
        a.memory = 100 * 1024 * 1024;
        let mut b = Processo::de_usuario(11, 0, "chrome.exe");
        b.path = "C:\\Users\\x\\Downloads\\chrome.exe".into();
        b.memory = 50 * 1024 * 1024;
        let groups = group_apps(&[a, b], &HashSet::new(), 1, 2);
        let chave_a = groups
            .iter()
            .find(|g| g.pids == [10])
            .map(|g| g.chave.clone())
            .unwrap();
        let allowed: BTreeSet<String> = [chave_a].into_iter().collect();
        assert_eq!(reclaimable_mb(&groups, &allowed), 50.0);
    }
    #[test]
    fn memoria_satura_sem_estourar() {
        let mut a = Processo::de_usuario(10, 0, "chrome.exe");
        a.memory = u64::MAX;
        let mut b = Processo::de_usuario(11, 10, "chrome.exe");
        b.memory = u64::MAX;
        let groups = group_apps(&[a, b], &HashSet::new(), 1, 2);
        assert_eq!(groups[0].memory, u64::MAX);
        assert!(reclaimable_mb(&groups, &BTreeSet::new()).is_finite());
    }
}
