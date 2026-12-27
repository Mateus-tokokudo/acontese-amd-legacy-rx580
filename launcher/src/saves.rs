// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os saves: o que há aqui, trazer os de outra instalação ou port (procurando no computador, de uma pasta ou de um ZIP),
//! os que vêm com o launcher e os backups.
//!
//! O motor guarda cada save em pastas numeradas (`saves\<usuário>\<serviço>\<save>\v<N>`), abre a de número mais alto
//! e apaga as outras. Por isso as pastas são trocadas inteiras: copiadas por cima, os saves trazidos sumiriam quando
//! os daqui tivessem um número maior. O que estava aqui vai para uma pasta de backup.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Lista das pastas de onde os saves já vieram: copiar de novo traria os antigos por cima dos novos.
const MIGRADOS: &str = "saves_migrados.txt";
/// As pastas com o progresso, dentro da pasta do título. O resto são configurações e temporários.
const PARTES: [&str; 2] = ["saves", "storage"];
const BACKUP: &str = "_backup_";
/// Uma cópia que ainda não terminou (ou que ficou pela metade).
const COPIANDO: &str = "_importando_";
/// Até onde a busca desce, e quantas pastas ela abre no máximo (a pessoa pode escolher um disco inteiro).
const NIVEIS: usize = 6;
const MAX_PASTAS: usize = 20_000;
/// O usuário que o motor dá ao jogo, igual em todos os ports.
const USUARIO: &str = "0009000000000001";
/// Os ajustes do jogo (brilho, câmera, legendas): ficam quando entra uma partida solta.
const AJUSTES: &str = "SettingsProfileSettings~";
/// O slot em que o jogo salva sozinho.
pub const AUTOMATICO: u32 = 15;
/// O maior ZIP que ainda pode ser de saves.
const MAX_ZIP: u64 = 512 << 20;

/// Os saves que vêm com o launcher: a pasta dentro de `saves_prontos`, o nome e o que a pessoa encontra nele.
pub const PRONTOS: [(&str, &str, &str); 2] = [
    ("casa_do_jason", "Casa do Jason", "O começo da história: o prólogo já passou e o Jason está em casa. Cerca de 3% do jogo"),
    ("70_por_cento", "70% do jogo", "A última missão feita foi \"Carros da companhia\". Save que circula na comunidade"),
];

/// Uma partida salva, como o jogo a descreve no começo do arquivo dela.
#[derive(Clone, Debug, PartialEq)]
pub struct Partida {
    pub titulo: String,
    pub slot: u32,
    /// Quanto do jogo está feito, de 0 a 100.
    pub progresso: Option<f32>,
    /// Segundos desde 1970.
    pub quando: u64,
}

fn ler_partida(dados: &Path) -> Option<Partida> {
    use std::io::Read;
    let mut b = [0u8; 0x160];
    std::fs::File::open(dados).ok()?.read_exact(&mut b).ok()?;
    let n = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    if &b[..4] != b"ASAV" {
        return None;
    }
    let letras: Vec<u16> = b[0x28..0x128].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let titulo: String = String::from_utf16_lossy(&letras).chars().filter(|c| !c.is_control()).collect();
    let slot = n(0x15C);
    // "(Salvamento automático) Prólogo": o slot já diz que é automático.
    let titulo = match titulo.split_once(") ") {
        Some((antes, resto)) if slot == AUTOMATICO && antes.starts_with('(') && !resto.is_empty() => resto.to_owned(),
        _ => titulo,
    };
    let feito = f32::from_bits(n(0x158));
    Some(Partida { titulo, slot, progresso: (0.0..=100.0).contains(&feito).then_some(feito), quando: n(0x20).into() })
}

/// O nome que está no `manifest` de um save, se for o de uma partida.
fn partida_do_manifest(pasta: &Path) -> Option<String> {
    let m = std::fs::read(pasta.join("manifest")).ok()?;
    let n = u32::from_le_bytes(*m.first_chunk::<4>()?) as usize;
    let nome = std::str::from_utf8(m.get(4..4usize.checked_add(n)?)?).ok()?;
    let slot = nome.strip_prefix("SARC")?;
    (slot.len() == 4 && slot.bytes().all(|b| b.is_ascii_digit())).then(|| nome.to_owned())
}

/// As pastas de `raiz` (ela também) com uma partida: `0`, `1` e `manifest`. Fica a mais nova de cada slot, e a mais nova
/// de todas vem primeiro. Não entra nas que `pular` recusa.
fn soltas(raiz: &Path, pular: &dyn Fn(&Path) -> bool) -> Vec<(String, PathBuf, Partida)> {
    let mut fila = std::collections::VecDeque::from([(raiz.to_owned(), 0)]);
    let (mut achadas, mut abertas) = (Vec::<(String, PathBuf, Partida)>::new(), 0);
    while let Some((d, nivel)) = fila.pop_front() {
        abertas += 1;
        let partida = partida_do_manifest(&d).filter(|_| d.join("1").is_file()).zip(ler_partida(&d.join("0")));
        if let Some((nome, p)) = partida {
            match achadas.iter_mut().find(|a| a.0 == nome) {
                Some(a) if a.2.quando < p.quando => *a = (nome, d, p),
                Some(_) => {}
                None => achadas.push((nome, d, p)),
            }
        } else if nivel < NIVEIS && abertas + fila.len() < MAX_PASTAS {
            fila.extend(subpastas(&d).into_iter().filter(|s| !pular(s)).map(|s| (s, nivel + 1)));
        }
    }
    achadas.sort_by_key(|a| std::cmp::Reverse(a.2.quando));
    achadas
}

/// Dá a cada save de `pasta` a data em que ele foi feito: o motor mostra ao jogo a do `manifest`, que se perde num ZIP.
fn datar(pasta: &Path) {
    for (_, d, p) in soltas(pasta, &|_| false) {
        for a in ["0", "1", "manifest"] {
            let f = std::fs::File::options().write(true).open(d.join(a));
            let _ = f.and_then(|f| f.set_modified(UNIX_EPOCH + Duration::from_secs(p.quando)));
        }
    }
}

/// As partidas da instalação cuja pasta do título é `titulo_dir`, da mais nova para a mais antiga.
pub fn partidas(titulo_dir: &Path) -> Vec<Partida> {
    soltas(&titulo_dir.join(PARTES[0]), &|_| false).into_iter().map(|a| a.2).collect()
}

fn ja_migrados(data_atual: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(data_atual.join(MIGRADOS)).unwrap_or_default().lines().map(PathBuf::from).collect()
}

/// Há progresso do jogo em `titulo_dir`?
pub fn tem_saves(titulo_dir: &Path) -> bool {
    PARTES.iter().any(|p| medir(&titulo_dir.join(p)).0 > 0)
}

#[derive(Clone, Debug)]
pub struct FonteSaves {
    pub origem: PathBuf,
    /// Onde está cada uma das `PARTES`.
    partes: [Option<PathBuf>; 2],
    pub arquivos: usize,
    mais_novo: SystemTime,
}

impl FonteSaves {
    /// A partida mais nova que está nela.
    pub fn ultima(&self) -> Option<Partida> {
        soltas(self.partes[0].as_deref()?, &|_| false).into_iter().next().map(|a| a.2)
    }
}

fn nome(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

/// O caminho como a pessoa o conhece, sem o prefixo que o Windows põe nos caminhos completos.
pub fn legivel(p: &Path) -> String {
    let s = p.display().to_string();
    match s.strip_prefix(r"\\?\UNC\") {
        Some(rede) => format!(r"\\{rede}"),
        None => s.strip_prefix(r"\\?\").map_or(s.clone(), str::to_owned),
    }
}

fn subpastas(d: &Path) -> Vec<PathBuf> {
    // `file_type` não segue atalhos: um que aponte para cima não vira uma busca sem fim.
    let it = std::fs::read_dir(d).into_iter().flatten().flatten();
    let mut v: Vec<PathBuf> = it.filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    v.sort();
    v
}

/// `d` é uma pasta `saves` deste título (com qualquer nome): `<usuário em 16 dígitos>\<serviço que termina no título>`?
fn pasta_de_saves(d: &Path, titulo: &str) -> bool {
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    let servico = |s: &str| s.len() == 36 && s.to_ascii_uppercase().ends_with(titulo);
    subpastas(d).iter().any(|u| hex(nome(u), 16) && subpastas(u).iter().any(|s| servico(nome(s)) && medir(s).0 > 0))
}

/// Os saves que estão em `d`: a pasta do título (ou uma cópia dela, com outro nome) ou a própria pasta `saves`.
fn fonte_em(d: &Path, titulo: &str) -> Option<FonteSaves> {
    let com_arquivos = |p: PathBuf| (medir(&p).0 > 0).then_some(p);
    let do_titulo = nome(d).to_ascii_uppercase().starts_with(titulo);
    let (origem, saves) = if pasta_de_saves(d, titulo) {
        (d.parent().filter(|_| nome(d) == PARTES[0]).unwrap_or(d), Some(d.to_owned()))
    } else if do_titulo || pasta_de_saves(&d.join(PARTES[0]), titulo) {
        (d, com_arquivos(d.join(PARTES[0])))
    } else {
        return None;
    };
    let storage = com_arquivos(origem.join(PARTES[1]));
    let medidas = [&saves, &storage].map(|p| p.as_deref().map_or((0, UNIX_EPOCH), medir));
    let arquivos = medidas[0].0 + medidas[1].0;
    // Quem decide qual é o mais novo são as partidas; os outros arquivos mudam a cada abertura.
    let mais_novo = if saves.is_some() { medidas[0].1 } else { medidas[1].1 };
    (arquivos > 0).then(|| FonteSaves { origem: origem.to_owned(), partes: [saves, storage], arquivos, mais_novo })
}

/// Os saves deste título dentro de `pasta` (ou em volta dela, se for uma pasta de dentro dos saves), do mais novo para
/// o mais antigo. Não conta a pasta `em_uso` nem os backups que o launcher fez, a não ser que a pessoa aponte para um.
pub fn procurar(pasta: &Path, titulo: &str, em_uso: &Path, niveis: usize) -> Vec<FonteSaves> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
    let (alvo, em_uso) = (real(pasta), real(em_uso));
    let em_volta = alvo.ancestors().take(5).find(|a| pasta_de_saves(a, titulo)).and_then(|s| fonte_em(s, titulo));
    let mut fila = std::collections::VecDeque::new();
    if em_volta.is_none() {
        fila.push_back((alvo, 0));
    }
    let mut achadas: Vec<FonteSaves> = em_volta.into_iter().collect();
    let mut abertas = 0;
    while let Some((d, nivel)) = fila.pop_front() {
        abertas += 1;
        if d == em_uso || nome(&d).contains(COPIANDO) || (nivel > 0 && backup_nosso(nome(&d), titulo)) {
            continue;
        }
        if let Some(f) = fonte_em(&d, titulo) {
            achadas.push(f);
        } else if nivel < niveis && abertas + fila.len() < MAX_PASTAS {
            fila.extend(subpastas(&d).into_iter().map(|s| (s, nivel + 1)));
        }
    }
    achadas.retain(|f| f.origem != em_uso);
    ordenar(&mut achadas);
    achadas
}

/// Primeiro as que têm partidas, e entre elas a mais nova: uma pasta só com `storage` não traria progresso nenhum.
fn ordenar(fontes: &mut [FonteSaves]) {
    fontes.sort_by_key(|f| std::cmp::Reverse((f.partes[0].is_some(), f.mais_novo)));
}

/// Um backup feito por `importar`: `<título>_backup_<número>`. Uma cópia que a pessoa fez com outro nome não é.
fn backup_nosso(nome: &str, titulo: &str) -> bool {
    let n = nome.strip_prefix(titulo).and_then(|r| r.strip_prefix(BACKUP));
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// O mesmo, na profundidade usada quando a pessoa escolhe a pasta.
pub fn procurar_na_escolhida(pasta: &Path, titulo: &str, em_uso: &Path) -> Vec<FonteSaves> {
    procurar(pasta, titulo, em_uso, NIVEIS)
}

/// De que port é a instalação em `origem`, pelo nome das pastas.
pub fn port(origem: &Path) -> &'static str {
    const PORTS: [(&str, &str); 13] = [
        ("acontese", "Acontese"),
        ("vodka", "vodka"),
        ("lmscenova", "LMScenova"),
        ("revictory", "ReVIctory"),
        ("victory", "VIctory"),
        ("darner", "Darner"),
        ("foxhound", "FoxHound"),
        ("leonida", "Mandy"),
        ("mandy", "Mandy"),
        ("kelvaroq", "Kelvaroq"),
        ("deviant", "deVIant"),
        ("larpcity", "LarpCity"),
        ("larp", "larp"),
    ];
    let pastas = origem.ancestors().map(|a| nome(a).to_ascii_lowercase());
    pastas.into_iter().find_map(|p| PORTS.iter().find(|(chave, _)| p.contains(chave))).map_or("Outra instalação", |(_, n)| n)
}

/// Procura saves neste computador: primeiro nas pastas em que os ports guardam os dados, depois nos discos, por até
/// `limite`. A mais nova vem primeiro.
pub fn procurar_no_computador(titulo: &str, em_uso: &Path, limite: Duration, parar: &AtomicBool) -> Vec<FonteSaves> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
    let mut lugares = Vec::new();
    for base in crate::setup::pastas_de_programas() {
        for programa in subpastas(&base) {
            lugares.extend(["data", "dados", "d3d12/data", "AconteseAMDLegacy/data", "app/AconteseAMDLegacy/data"].map(|s| programa.join(s).join(titulo)));
        }
    }
    crate::setup::andar_nos_discos(7, limite, parar, &mut |pasta| {
        let do_titulo = nome(pasta).get(..titulo.len()).is_some_and(|n| n.eq_ignore_ascii_case(titulo));
        if do_titulo || nome(pasta) == PARTES[0] {
            lugares.push(pasta.to_owned());
        }
        do_titulo
    });
    juntar(lugares, titulo, &real(em_uso))
}

fn juntar(lugares: Vec<PathBuf>, titulo: &str, em_uso: &Path) -> Vec<FonteSaves> {
    let mut achadas: Vec<FonteSaves> = Vec::new();
    for l in lugares.into_iter().filter(|l| l.is_dir()) {
        let l = std::fs::canonicalize(&l).unwrap_or(l);
        if l.starts_with(em_uso) || backup_nosso(nome(&l), titulo) || nome(&l).contains(COPIANDO) {
            continue;
        }
        // Sem partida nenhuma, não há o que trazer.
        let fonte = fonte_em(&l, titulo).filter(|f| f.partes[0].is_some() && f.origem != em_uso);
        if let Some(f) = fonte.filter(|f| !achadas.iter().any(|a| a.origem == f.origem)) {
            achadas.push(f);
        }
    }
    ordenar(&mut achadas);
    achadas
}

/// Os backups feitos por `importar`, do mais novo para o mais antigo, com a hora de cada um.
pub fn backups(dados: &Path, titulo: &str) -> Vec<(FonteSaves, u64)> {
    let pastas = subpastas(dados).into_iter().filter(|d| backup_nosso(nome(d), titulo));
    let mut v: Vec<(FonteSaves, u64)> =
        pastas.filter_map(|d| Some((fonte_em(&d, titulo)?, nome(&d).rsplit('_').next()?.parse().ok()?))).collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.1));
    v
}

/// De onde vêm os saves que vão entrar.
#[derive(Clone, Debug)]
pub enum Origem {
    Pasta(PathBuf),
    Zip(PathBuf),
    /// Um dos `PRONTOS`.
    Pronto(usize),
}

/// Uma pasta temporária, apagada no fim.
pub struct Temporaria(PathBuf);

impl Temporaria {
    fn nova() -> Result<Self, String> {
        let quando = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let p = std::env::temp_dir().join(format!("acontese-saves-{}-{quando}", std::process::id()));
        std::fs::create_dir_all(&p).map_err(|e| format!("não deu para criar {}: {e}", p.display()))?;
        Ok(Self(p))
    }
}

impl Drop for Temporaria {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// O que há em `origem`, pronto para o `importar`; a pasta temporária tem de viver até lá. Uma lista vazia é "não achei".
pub fn preparar(origem: &Origem, dados: &Path, titulo: &str) -> Result<(Vec<FonteSaves>, Temporaria), String> {
    let (tmp, aqui) = (Temporaria::nova()?, dados.join(titulo));
    let (mut raiz, mut mostrar) = (PathBuf::new(), None);
    match origem {
        Origem::Pasta(p) => {
            raiz.clone_from(p);
            let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
            if real(p).starts_with(real(&aqui)) {
                return Err("Esses já são os saves daqui. Escolha a pasta de outra instalação.".to_owned());
            }
        }
        Origem::Zip(z) => {
            raiz = tmp.0.join("zip");
            abrir_zip(z, &raiz)?;
            mostrar = Some(z);
        }
        Origem::Pronto(i) => raiz = crate::config::base_dir().join("saves_prontos").join(PRONTOS[*i].0),
    }
    let mut fontes = procurar_na_escolhida(&raiz, titulo, &aqui);
    fontes.retain(|f| f.partes[0].is_some() || matches!(origem, Origem::Pasta(_)));
    // Sem uma pasta de saves inteira, valem as partidas soltas; as daqui e as dos backups não são de fora.
    if !fontes.iter().any(|f| f.partes[0].is_some()) {
        let nosso = |p: &Path| p.parent() == Some(dados) && (nome(p).starts_with(titulo) || nome(p).contains(COPIANDO));
        let partidas = soltas(&raiz, &nosso);
        if !partidas.is_empty() {
            fontes.insert(0, montar(&partidas, &aqui, titulo, &raiz, &tmp.0.join("saves"))?);
        }
    }
    // A pessoa conhece o ZIP, não a pasta temporária em que ele foi aberto.
    if let Some(z) = mostrar {
        for f in &mut fontes {
            f.partes[0].iter().for_each(|s| datar(s));
            f.mais_novo = f.ultima().map_or(UNIX_EPOCH, |p| UNIX_EPOCH + Duration::from_secs(p.quando));
            f.origem.clone_from(z);
        }
        ordenar(&mut fontes);
    }
    Ok((fontes, tmp))
}

/// Põe em `saves` as partidas soltas, na estrutura do motor, com os ajustes do jogo que já estão `aqui`.
fn montar(partidas: &[(String, PathBuf, Partida)], aqui: &Path, titulo: &str, origem: &Path, saves: &Path) -> Result<FonteSaves, String> {
    let dentro = Path::new(USUARIO).join(format!("00000000-0000-0000-0000-0000{}", titulo.to_ascii_lowercase()));
    let destino = saves.join(&dentro);
    let mut arquivos = 0;
    for (nome, pasta, _) in partidas {
        // O nome da pasta leva a soma FNV-1a do nome do save: sem ela certa, o motor ignora a pasta.
        let soma = nome.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
        let versao = destino.join(format!("{nome}~{soma:016x}")).join("v1");
        std::fs::create_dir_all(&versao).map_err(|e| format!("não deu para criar {}: {e}", versao.display()))?;
        for a in ["0", "1", "manifest"] {
            std::fs::copy(pasta.join(a), versao.join(a)).map_err(|e| format!("não deu para copiar {}: {e}", pasta.join(a).display()))?;
            arquivos += 1;
        }
    }
    datar(saves);
    for d in subpastas(&aqui.join(PARTES[0]).join(&dentro)).iter().filter(|d| nome(d).starts_with(AJUSTES)) {
        copiar(d, &destino.join(nome(d)))?;
    }
    Ok(FonteSaves { origem: origem.to_owned(), partes: [Some(saves.to_owned()), None], arquivos, mais_novo: UNIX_EPOCH })
}

/// Abre em `destino` o que pode ser save dentro do ZIP: os arquivos do motor não têm extensão.
fn abrir_zip(zip: &Path, destino: &Path) -> Result<(), String> {
    let erro = |e: std::io::Error| format!("não deu para ler {}: {e}", zip.display());
    if std::fs::metadata(zip).map_err(erro)?.len() > MAX_ZIP {
        return Err("Esse ZIP é grande demais para ser de saves.".to_owned());
    }
    std::fs::create_dir_all(destino).map_err(|e| format!("não deu para criar {}: {e}", destino.display()))?;
    let mut total = 0u64;
    let mut querer = |caminho: &str, tamanho: usize| {
        let arquivo = caminho.rsplit('/').next().unwrap_or_default();
        let serve = (!arquivo.contains('.') || matches!(arquivo, ".display" | "settings.xml")) && crate::instalador::dentro(caminho);
        total += if serve { tamanho as u64 } else { 0 };
        serve && total <= MAX_ZIP
    };
    crate::setup::para_alguns_no_zip(&std::fs::read(zip).map_err(erro)?, &mut querer, &mut |caminho, dados| {
        let para = destino.join(caminho);
        let pasta = para.parent().unwrap_or(destino);
        std::fs::create_dir_all(pasta).and_then(|()| std::fs::write(&para, dados)).map_err(|e| format!("não deu para gravar {}: {e}", para.display()))
    })
}

/// Procura saves de instalações antigas ao lado do launcher e na pasta do jogo.
pub fn detectar_saves_legados(data_atual: &Path, game_dir: &str) -> Vec<FonteSaves> {
    let Some(titulo) = crate::instalacao::titulo(game_dir, data_atual) else { return Vec::new() };
    let exe_dir = crate::config::exe_dir();
    let mut lugares = vec![
        exe_dir.join("acontese").join("dados"),
        exe_dir.join("dados").join(&titulo),
        exe_dir.join("saves"),
        exe_dir.join("data").join(&titulo),
        crate::config::base_dir().join("data").join(&titulo),
    ];
    if !game_dir.trim().is_empty() {
        let g = Path::new(game_dir);
        lugares.push(g.join("acontese").join("dados").join(&titulo));
        lugares.push(g.join("data").join(&titulo));
    }
    let migrados = ja_migrados(data_atual);
    let em_uso = data_atual.join(&titulo);
    let mut achadas: Vec<FonteSaves> = Vec::new();
    for l in lugares.iter().filter(|l| l.is_dir()) {
        for f in procurar(l, &titulo, &em_uso, 1) {
            let ja_veio = migrados.iter().any(|m| *m == f.origem || f.partes[0].as_ref() == Some(m));
            if !ja_veio && !achadas.iter().any(|a| a.origem == f.origem) {
                achadas.push(f);
            }
        }
    }
    ordenar(&mut achadas);
    achadas
}

/// Troca os saves de `data_atual` pelos de `fonte`. Devolve quantos arquivos vieram e onde ficaram os que estavam aqui.
pub fn importar(fonte: &FonteSaves, data_atual: &Path, titulo: &str) -> Result<(usize, Option<PathBuf>), String> {
    let destino = data_atual.join(titulo);
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let livre = |tipo: &str| (agora..).map(|n| data_atual.join(format!("{titulo}{tipo}{n}"))).find(|p| !p.exists()).expect("há um nome livre");
    let (novo, backup) = (livre(COPIANDO), livre(BACKUP));
    // Primeiro a cópia inteira, ao lado; só depois a troca, que é rápida e tem volta.
    let r = copiar_partes(fonte, &novo).and_then(|n| trocar(fonte, &novo, &destino, &backup).map(|guardou| (n, guardou)));
    let _ = std::fs::remove_dir_all(&novo);
    let (copiados, guardou) = r?;
    let mut lista = ja_migrados(data_atual);
    if !lista.contains(&fonte.origem) {
        lista.push(fonte.origem.clone());
    }
    let texto: String = lista.iter().map(|p| format!("{}\n", p.display())).collect();
    let _ = std::fs::write(data_atual.join(MIGRADOS), texto);
    Ok((copiados, guardou.then_some(backup)))
}

fn copiar_partes(fonte: &FonteSaves, novo: &Path) -> Result<usize, String> {
    let mut n = 0;
    for (parte, de) in PARTES.iter().zip(&fonte.partes) {
        if let Some(de) = de {
            n += copiar(de, &novo.join(parte))?;
        }
    }
    Ok(n)
}

/// Põe as partes copiadas no lugar das que estão em `destino`; se algo falha, desfaz. `true` se havia o que guardar.
fn trocar(fonte: &FonteSaves, novo: &Path, destino: &Path, backup: &Path) -> Result<bool, String> {
    let mover = |de: &Path, para: &Path| {
        if let Some(p) = para.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("não deu para criar {}: {e}", p.display()))?;
        }
        // No Windows, quem está lendo a pasta (a própria tela, um antivírus) segura a mudança por um instante.
        let tentar = || std::fs::rename(de, para);
        let r = (0..5).fold(tentar(), |r, _| r.or_else(|_| {
            std::thread::sleep(Duration::from_millis(if cfg!(windows) { 120 } else { 0 }));
            tentar()
        }));
        r.map_err(|e| format!("não deu para mover {} para {}: {e}", de.display(), para.display()))
    };
    let mut feitos: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (parte, _) in PARTES.iter().zip(&fonte.partes).filter(|(_, de)| de.is_some()) {
        let aqui = destino.join(parte);
        let guardar = aqui.exists().then(|| (aqui.clone(), backup.join(parte)));
        for (de, para) in guardar.into_iter().chain([(novo.join(parte), aqui)]) {
            if let Err(e) = mover(&de, &para) {
                for (de, para) in feitos.iter().rev() {
                    let _ = std::fs::rename(para, de);
                }
                let _ = std::fs::remove_dir(backup);
                return Err(e);
            }
            feitos.push((de, para));
        }
    }
    Ok(feitos.iter().any(|(_, para)| para.starts_with(backup)))
}

/// Quantos arquivos há em `dir` e quando o mais novo mudou.
fn medir(dir: &Path) -> (usize, SystemTime) {
    let mut total = (0, UNIX_EPOCH);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        let (n, quando) = if t.is_dir() {
            medir(&e.path())
        } else {
            (1, e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH))
        };
        total = (total.0 + n, total.1.max(quando));
    }
    total
}

/// Copia uma pasta inteira. A data de cada arquivo vai junto: o jogo a mostra e a usa para saber qual save é o último.
fn copiar(de: &Path, para: &Path) -> Result<usize, String> {
    let erro = |p: &Path, e: std::io::Error| format!("não deu para copiar {}: {e}", p.display());
    std::fs::create_dir_all(para).map_err(|e| format!("não deu para criar {}: {e}", para.display()))?;
    let mut n = 0;
    for entrada in std::fs::read_dir(de).map_err(|e| erro(de, e))? {
        let entrada = entrada.map_err(|e| erro(de, e))?;
        let (p, tipo) = (entrada.path(), entrada.file_type().map_err(|e| erro(de, e))?);
        let saida = para.join(entrada.file_name());
        if tipo.is_dir() {
            n += copiar(&p, &saida)?;
        } else if tipo.is_file() {
            let mut origem = std::fs::File::open(&p).map_err(|e| erro(&p, e))?;
            let dados = origem.metadata().map_err(|e| erro(&p, e))?;
            let mut novo = std::fs::File::create(&saida).map_err(|e| erro(&p, e))?;
            let lidos = std::io::copy(&mut origem, &mut novo).map_err(|e| erro(&p, e))?;
            if lidos != dados.len() {
                return Err(format!("{} mudou durante a cópia", p.display()));
            }
            if let Ok(quando) = dados.modified() {
                let _ = novo.set_modified(quando);
            }
            novo.sync_all().map_err(|e| erro(&p, e))?;
            n += 1;
        } else {
            // Pular em silêncio deixaria a cópia sem parte dos saves.
            return Err(format!("{} é um atalho para outro lugar. Copie a pasta de verdade e tente de novo.", p.display()));
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const T: &str = "0102030A";
    const SERVICO: &str = "saves/0009000000000001/00000000-0000-0000-0000-00000102030a";

    fn raiz(nome: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("aal-saves-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        std::fs::canonicalize(r).unwrap()
    }

    /// Um save com a versão `v`, mudado `dias` dias depois de 1970.
    fn save(titulo_dir: &Path, v: u32, dias: u64) -> PathBuf {
        let d = titulo_dir.join(SERVICO).join(format!("SARC0015~aa/v{v}"));
        std::fs::create_dir_all(&d).unwrap();
        for a in ["0", "manifest"] {
            std::fs::write(d.join(a), format!("versão {v}")).unwrap();
            let f = std::fs::File::options().write(true).open(d.join(a)).unwrap();
            f.set_modified(UNIX_EPOCH + Duration::from_secs(dias * 86_400)).unwrap();
        }
        d
    }

    #[test]
    fn importar_troca_a_pasta_inteira_guarda_a_antiga_e_da_para_voltar() {
        let r = raiz("troca");
        let (velha, dados) = (r.join("outra").join(T), r.join("data"));
        save(&velha, 479, 10);
        std::fs::write(velha.join("settings.ini"), "da outra").unwrap();
        // Aqui já há uma versão de número maior, e uma configuração que tem que ficar.
        save(&dados.join(T), 500, 5);
        std::fs::write(dados.join(T).join("settings.ini"), "daqui").unwrap();

        let em_uso = dados.join(T);
        let achadas = procurar_na_escolhida(&r.join("outra"), T, &em_uso);
        assert_eq!(achadas.len(), 1);
        let (n, backup) = importar(&achadas[0], &dados, T).unwrap();
        assert_eq!(n, 2);
        let save_dir = em_uso.join(SERVICO).join("SARC0015~aa");
        assert!(save_dir.join("v479/0").is_file() && !save_dir.join("v500").exists());
        let quando = std::fs::metadata(save_dir.join("v479/manifest")).unwrap().modified().unwrap();
        assert_eq!(quando, UNIX_EPOCH + Duration::from_secs(10 * 86_400));
        assert_eq!(std::fs::read_to_string(em_uso.join("settings.ini")).unwrap(), "daqui");
        assert!(velha.join(SERVICO).join("SARC0015~aa/v479/0").is_file());
        assert_eq!(ja_migrados(&dados), [velha]);

        // O backup é uma pasta que dá para importar de volta; sem apontar para ele, não aparece.
        let backup = backup.unwrap();
        assert!(procurar_na_escolhida(&dados, T, &em_uso).is_empty());
        let volta = procurar_na_escolhida(&backup, T, &em_uso);
        assert_eq!(volta.len(), 1);
        std::fs::remove_dir_all(dados.join(T).join("saves")).unwrap();
        assert_eq!(importar(&volta[0], &dados, T).unwrap(), (2, None));
        assert!(save_dir.join("v500/0").is_file());
        assert!(!std::fs::read_dir(&dados).unwrap().flatten().any(|e| nome(&e.path()).contains("importando")));
        let _ = std::fs::remove_dir_all(&r);
    }

    /// Os três arquivos de uma partida, como o jogo e o motor os gravam.
    fn partida(slot: u32, titulo: &str, feito: f32, quando: u32) -> [(&'static str, Vec<u8>); 3] {
        let mut b = vec![0u8; 0x180];
        b[..4].copy_from_slice(b"ASAV");
        b[0x20..0x24].copy_from_slice(&quando.to_le_bytes());
        for (i, l) in titulo.encode_utf16().enumerate() {
            b[0x28 + i * 2..][..2].copy_from_slice(&l.to_le_bytes());
        }
        b[0x158..0x15C].copy_from_slice(&feito.to_le_bytes());
        b[0x15C..0x160].copy_from_slice(&slot.to_le_bytes());
        let nome = format!("SARC{slot:04}");
        let manifest = [&8u32.to_le_bytes()[..], nome.as_bytes(), &0u32.to_le_bytes()[..]].concat();
        [("0", b), ("1", vec![0; 296]), ("manifest", manifest)]
    }

    fn gravar(pasta: &Path, arquivos: &[(&str, Vec<u8>)]) {
        std::fs::create_dir_all(pasta).unwrap();
        for (a, dados) in arquivos {
            std::fs::write(pasta.join(a), dados).unwrap();
        }
    }

    fn zipar(para: &Path, prefixos: &[(&str, &[(&str, Vec<u8>)])]) {
        let nomes: Vec<(String, &[u8])> =
            prefixos.iter().flat_map(|(p, v)| v.iter().map(move |(a, d)| (format!("{p}{a}"), d.as_slice()))).collect();
        let lista: Vec<(&str, &[u8])> = nomes.iter().map(|(n, d)| (n.as_str(), *d)).collect();
        std::fs::write(para, crate::instalador::tests::zip(&lista)).unwrap();
    }

    #[test]
    fn le_o_que_o_jogo_escreve_na_partida() {
        let r = raiz("ler");
        gravar(&r.join("a"), &partida(15, "(Salvamento automático) Prólogo", 2.97, 1000));
        gravar(&r.join("b"), &partida(1, "Um (dois) três", f32::NAN, 3000));
        let v = partidas_em(&r);
        assert_eq!((v[0].titulo.as_str(), v[0].slot, v[0].progresso, v[0].quando), ("Um (dois) três", 1, None, 3000));
        assert_eq!((v[1].titulo.as_str(), v[1].slot, v[1].progresso), ("Prólogo", AUTOMATICO, Some(2.97)));
        // Um arquivo cortado ou de outra coisa não é partida.
        std::fs::write(r.join("a/0"), "ASAV").unwrap();
        std::fs::write(r.join("b/manifest"), [255, 255, 255, 255, b'S']).unwrap();
        assert!(partidas_em(&r).is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }

    fn partidas_em(p: &Path) -> Vec<Partida> {
        soltas(p, &|_| false).into_iter().map(|a| a.2).collect()
    }

    #[test]
    fn zip_de_qualquer_formato_entra_com_a_data_certa() {
        let r = raiz("zip");
        let dados = r.join("data");
        let (p, z) = (partida(3, "Do ZIP", 40.0, 86_400), r.join("saves.zip"));
        let container = format!("{SERVICO}/SARC0003~aa/v7/");
        let sem_saves = container.strip_prefix("saves/").unwrap().to_owned();
        // A instalação inteira, a pasta `saves`, o que há dentro dela e o save sozinho.
        for (prefixo, sozinho) in [(format!("larp/data/{T}/{container}"), false), (container.clone(), false), (sem_saves, false), (String::new(), true), ("Meu save/".into(), true)] {
            zipar(&z, &[(&prefixo, &p), ("../fora/", &p), ("", &[("leia.txt", b"oi".to_vec()), ("larp.exe", b"MZ".to_vec())])]);
            let (fontes, tmp) = preparar(&Origem::Zip(z.clone()), &dados, T).unwrap();
            assert_eq!((fontes.len(), &fontes[0].origem), (1, &z), "{prefixo}");
            importar(&fontes[0], &dados, T).unwrap();
            let pasta = tmp.0.clone();
            drop(tmp);
            assert!(!pasta.exists() && !r.join("fora").exists());
            let v = partidas(&dados.join(T));
            assert_eq!((v.len(), v[0].titulo.as_str(), v[0].slot), (1, "Do ZIP", 3), "{prefixo}");
            // O nome da pasta de um save sozinho é o que o motor calcula.
            let versao = if sozinho { "SARC0003~f3a9b3e1a0576ae3/v1" } else { "SARC0003~aa/v7" };
            let manifest = dados.join(T).join(SERVICO).join(versao).join("manifest");
            assert_eq!(std::fs::metadata(manifest).unwrap().modified().unwrap(), UNIX_EPOCH + Duration::from_secs(86_400), "{prefixo}");
        }
        assert!(!std::fs::read_dir(&dados).unwrap().flatten().any(|e| e.path().join("larp.exe").exists()));
        // Sem save nenhum, a lista vem vazia; o que não é ZIP dá erro.
        zipar(&z, &[("", &[("foto", b"x".to_vec())])]);
        assert!(preparar(&Origem::Zip(z.clone()), &dados, T).unwrap().0.is_empty());
        std::fs::write(&z, "Rar!").unwrap();
        assert!(preparar(&Origem::Zip(z), &dados, T).is_err());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn save_solto_fica_so_ele_e_os_ajustes_do_jogo() {
        let r = raiz("solto");
        let dados = r.join("data");
        let servico = dados.join(T).join(SERVICO);
        gravar(&servico.join("SARC0015~aa/v9"), &partida(15, "Daqui", 10.0, 9_000));
        gravar(&servico.join("SettingsProfileSettings~bb/v2"), &[("0", b"brilho".to_vec()), ("manifest", b"m".to_vec())]);
        gravar(&servico.join("Player~cc/v2"), &[("0", b"perfil".to_vec())]);
        gravar(&r.join("baixado"), &partida(1, "PS5", 70.0, 5_000));
        let (fontes, _tmp) = preparar(&Origem::Pasta(r.join("baixado")), &dados, T).unwrap();
        let (n, backup) = importar(&fontes[0], &dados, T).unwrap();
        assert_eq!(n, 5);
        let mut aqui: Vec<String> = subpastas(&servico).iter().map(|p| nome(p).to_owned()).collect();
        aqui.sort();
        assert_eq!(aqui, ["SARC0001~f3a9b5e1a0576e49", "SettingsProfileSettings~bb"]);
        assert_eq!(std::fs::read(servico.join("SettingsProfileSettings~bb/v2/0")).unwrap(), b"brilho");
        // O backup tem tudo o que havia, e volta por inteiro.
        let lista = backups(&dados, T);
        assert_eq!((lista.len(), Some(&lista[0].0.origem)), (1, backup.as_ref()));
        assert_eq!(lista[0].0.ultima().unwrap().titulo, "Daqui");
        let (volta, _tmp) = preparar(&Origem::Pasta(lista[0].0.origem.clone()), &dados, T).unwrap();
        importar(&volta[0], &dados, T).unwrap();
        assert!(servico.join("Player~cc/v2/0").is_file() && !servico.join("SARC0001~f3a9b5e1a0576e49").exists());
        assert_eq!(partidas(&dados.join(T))[0].titulo, "Daqui");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn os_saves_daqui_nunca_sao_remontados() {
        let r = raiz("daqui");
        let dados = r.join("data");
        let aqui = dados.join(T);
        gravar(&aqui.join(SERVICO).join("SARC0015~aa/v9"), &partida(15, "Daqui", 10.0, 9_000));
        gravar(&aqui.join(SERVICO).join("Player~cc/v2"), &[("0", b"perfil".to_vec())]);
        gravar(&dados.join(format!("{T}_backup_7")).join(SERVICO).join("SARC0002~bb/v1"), &partida(2, "Antigo", 5.0, 1_000));
        // A pasta em uso e o que há nela dão erro; a pasta de dados inteira não tem nada de fora.
        for p in [aqui.clone(), aqui.join("saves"), aqui.join(SERVICO).join("SARC0015~aa")] {
            assert!(preparar(&Origem::Pasta(p), &dados, T).is_err());
        }
        assert!(preparar(&Origem::Pasta(dados.clone()), &dados, T).unwrap().0.is_empty());
        // Ao lado de uma instalação sem partidas, é o save solto que entra, e ela fica por último.
        let baixados = r.join("baixados");
        std::fs::create_dir_all(baixados.join("larp").join(T).join("storage")).unwrap();
        std::fs::write(baixados.join("larp").join(T).join("storage/GA"), "x").unwrap();
        gravar(&baixados.join("save"), &partida(1, "Solto", 70.0, 5_000));
        let (fontes, _tmp) = preparar(&Origem::Pasta(baixados), &dados, T).unwrap();
        assert_eq!((fontes.len(), fontes[0].ultima().unwrap().titulo.as_str()), (2, "Solto"));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[cfg(unix)]
    #[test]
    fn atalho_na_origem_para_antes_de_mexer_nos_daqui() {
        let r = raiz("atalho");
        let (fora, dados) = (r.join("outra").join(T), r.join("data"));
        save(&fora, 1, 1);
        save(&dados.join(T), 7, 2);
        std::os::unix::fs::symlink(r.join("outra"), fora.join(SERVICO).join("SARC0001~cc")).unwrap();
        assert!(importar(&procurar_na_escolhida(&fora, T, &dados.join(T))[0], &dados, T).is_err());
        assert!(dados.join(T).join(SERVICO).join("SARC0015~aa/v7/0").is_file() && backups(&dados, T).is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn os_saves_prontos_do_pacote_estao_inteiros() {
        let pasta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pacote/saves_prontos");
        // O repositório público não traz a pasta `pacote`; o ZIP de fontes, sim.
        if !pasta.is_dir() {
            return;
        }
        for ((sub, nome, _), (slot, de, ate)) in PRONTOS.iter().zip([(0, 2.0, 4.0), (1, 70.0, 71.0)]) {
            let v = partidas_em(&pasta.join(sub));
            assert!(v.len() == 1 && v[0].slot == slot && (de..ate).contains(&v[0].progresso.unwrap()), "{nome}: {v:?}");
        }
    }

    #[test]
    fn de_que_port_e_a_pasta_e_o_que_a_busca_deixa_de_fora() {
        for (caminho, qual) in [
            ("/home/a/.wine/drive_c/users/a/AppData/Local/larp/data", "larp"),
            ("/jogos/acontese-amdlegacy/victory-rx580/data", "VIctory"),
            ("/x/app.skuza.vodka/data", "vodka"),
            ("/x/Coisas/data", "Outra instalação"),
        ] {
            assert_eq!(port(&Path::new(caminho).join(T)), qual, "{caminho}");
        }
        let r = raiz("juntar");
        let (a, em_uso) = (r.join("larp/data").join(T), r.join("aqui").join(T));
        save(&a, 1, 5);
        save(&em_uso, 1, 9);
        let nosso = r.join("aqui").join(format!("{T}_backup_5"));
        save(&nosso, 1, 7);
        // O mesmo lugar visto duas vezes entra uma vez só.
        let achadas = juntar(vec![a.clone(), a.join("saves"), em_uso.clone(), em_uso.join("saves"), nosso, r.join("nada")], T, &em_uso);
        assert_eq!(achadas.iter().map(|f| &f.origem).collect::<Vec<_>>(), [&a]);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn caminho_legivel_sem_o_prefixo_do_windows() {
        for (de, para) in [(r"\\?\C:\Jogos\GTA", r"C:\Jogos\GTA"), (r"\\?\UNC\pc\jogos", r"\\pc\jogos"), ("/home/a", "/home/a")] {
            assert_eq!(legivel(Path::new(de)), para);
        }
    }

    #[test]
    fn acha_os_saves_de_qualquer_pasta_em_volta_e_o_mais_novo_vem_primeiro() {
        let r = raiz("busca");
        let (a, b, em_uso) = (r.join("jogo/A/data").join(T), r.join("jogo/B/dados").join(T), r.join("aqui").join(T));
        let v = save(&a, 3, 1);
        save(&b, 2, 9);
        std::fs::create_dir_all(a.join("storage")).unwrap();
        std::fs::write(a.join("storage/GA"), "x").unwrap();
        let origens = |p: &Path| -> Vec<PathBuf> { procurar_na_escolhida(p, T, &em_uso).into_iter().map(|f| f.origem).collect() };
        assert_eq!(origens(&r), [b.clone(), a.clone()]);
        let mut p = v.as_path();
        // Da pasta da versão até a do título, passando pela `saves`: sempre a mesma origem, com o `storage` junto.
        while p != r.join("jogo/A") {
            assert_eq!(origens(p), [a.clone()], "{}", p.display());
            assert_eq!(procurar_na_escolhida(p, T, &em_uso)[0].arquivos, 3);
            p = p.parent().unwrap();
        }
        // Uma instalação que só foi aberta, sem partida nenhuma, não passa na frente, mesmo mexida por último.
        let c = r.join("jogo/C").join(T).join("storage");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(c.join("GA"), "x").unwrap();
        assert_eq!(origens(&r), [b.clone(), a.clone(), c.parent().unwrap().to_owned()]);
        // Uma cópia feita pela pessoa aparece, mesmo com "backup" no nome.
        let copia = r.join("jogo").join(format!("{T}_backup_meu"));
        save(&copia, 1, 20);
        assert_eq!(origens(&r)[0], copia);
        assert!(backup_nosso(&format!("{T}_backup_17"), T) && !backup_nosso(&format!("{T}_backup_"), T));
        // A pasta `saves` copiada com outro nome também serve; a de outro jogo e a que está em uso, não.
        let solta = r.join("meus saves");
        std::fs::rename(b.join("saves"), &solta).unwrap();
        assert_eq!(origens(&solta), [solta.clone()]);
        assert!(procurar_na_escolhida(&a, "0102030B", &em_uso).is_empty());
        assert!(procurar_na_escolhida(&a, T, &a).is_empty());
        assert!(tem_saves(&a) && !tem_saves(&r));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn troca_que_falha_no_meio_volta_atras() {
        let r = raiz("volta");
        let (velha, dados) = (r.join("outra").join(T), r.join("data"));
        save(&velha, 1, 1);
        save(&dados.join(T), 7, 2);
        let f = &procurar_na_escolhida(&velha, T, &dados.join(T))[0];
        let novo = r.join("novo");
        copiar_partes(f, &novo).unwrap();
        // O lugar do backup está ocupado por um arquivo: a primeira mudança já falha.
        std::fs::write(r.join("ocupado"), "x").unwrap();
        assert!(trocar(f, &novo, &dados.join(T), &r.join("ocupado")).is_err());
        assert!(dados.join(T).join(SERVICO).join("SARC0015~aa/v7/0").is_file());
        // A cópia sumiu depois do backup: sem o que pôr no lugar, os daqui voltam.
        std::fs::remove_dir_all(&novo).unwrap();
        assert!(trocar(f, &novo, &dados.join(T), &r.join("bk")).is_err());
        assert!(dados.join(T).join(SERVICO).join("SARC0015~aa/v7/0").is_file() && !r.join("bk").exists());
        let _ = std::fs::remove_dir_all(&r);
    }
}
