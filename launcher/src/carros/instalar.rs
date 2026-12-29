// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.12.1, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Pôr e tirar um carro da pasta de mods.
//!
//! O Car Loader só aceita os carros novos se todas as listas estiverem lá e certas, e um carro que está numa lista sem
//! os arquivos dele fecha o jogo. Por isso as listas são refeitas inteiras a cada mudança, a partir do que já existia
//! antes do launcher (`base`) e da parte de cada carro, e tudo o que muda no disco passa por [`Mudanca`], que desfaz se
//! algo falhar no meio.

use super::listas::{Registro, juntar_direcao, juntar_grupo, juntar_nomes, juntar_registro};
use super::{Carloader, Carro, Catalogo, Res, Situacao, Tipo};
use crate::atualizar::sha256_hex;
use crate::{net, setup};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

/// A pasta do launcher dentro da pasta de mods.
const NOSSA: &str = "acontese-carros";
const REGISTRO: &str = "merged.zmt";
const NOMES: &str = "vehiclelist.zmt";
const DIRECAO: &str = "vehiclehandling.zmt";
/// As listas que não dependem do grupo do carro. Toda outra `.zmt` da pasta é a de um grupo.
const FIXAS: [&str; 3] = [REGISTRO, NOMES, DIRECAO];
const MENU: &str = "carros-do-menu.txt";
/// O conteúdo do `menu.txt` que desliga a lista de carros do Car Loader.
pub const MENU_DESLIGADO: &[u8] = b"off";
const MODELOS: [&str; 3] = ["", "_hi", "_mid"];
const FICHAS: [&str; 3] = ["hullinfo", "handlinginfo", "vehicleinfostr"];

/// Nome do arquivo → conteúdo.
type Listas = BTreeMap<String, Vec<u8>>;

fn erro_em(p: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("não deu para mexer em {}: {e}", p.display())
}

fn pasta_novos(mods: &Path) -> PathBuf {
    mods.join("carloader").join("new")
}

fn ficha(mods: &Path, id: &str) -> PathBuf {
    mods.join(NOSSA).join("carros").join(id)
}

fn feitas(mods: &Path) -> PathBuf {
    mods.join(NOSSA).join("feitas.txt")
}

fn subpastas(p: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).filter_map(|e| Some((e.file_name().into_string().ok()?, e.path()))).collect();
    v.sort();
    v
}

/// As listas (`.zmt`) soltas numa pasta.
fn ler_listas(p: &Path) -> Res<Listas> {
    let mut l = Listas::new();
    for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
        let Ok(nome) = e.file_name().into_string() else { continue };
        let nome = nome.to_ascii_lowercase();
        if nome.ends_with(".zmt") && e.path().is_file() {
            l.insert(nome, std::fs::read(e.path()).map_err(erro_em(&e.path()))?);
        }
    }
    Ok(l)
}

fn resumo(l: &Listas) -> String {
    l.iter().map(|(n, d)| format!("{n} {}\n", blake3::hash(d).to_hex())).collect()
}

// -------------------------------------------------------------------------------------------------------------
// Mudar o disco sem deixar pela metade
// -------------------------------------------------------------------------------------------------------------

/// Cada arquivo trocado ou tirado vai antes para `desfazer`, e o diário diz de onde ele veio: se o launcher for fechado
/// no meio, a próxima mudança começa desfazendo.
struct Mudanca {
    mods: PathBuf,
    pasta: PathBuf,
    diario: std::fs::File,
    n: usize,
    pronta: bool,
}

impl Mudanca {
    fn nova(mods: &Path) -> Res<Self> {
        desfazer(mods)?;
        let pasta = mods.join(NOSSA).join("desfazer");
        std::fs::create_dir_all(&pasta).map_err(erro_em(&pasta))?;
        let p = pasta.join("diario.txt");
        let diario = std::fs::File::create(&p).map_err(erro_em(&p))?;
        Ok(Self { mods: mods.to_path_buf(), pasta, diario, n: 0, pronta: false })
    }

    fn anotar(&mut self, tinha: bool, p: &Path) -> Res<PathBuf> {
        let rel = p.strip_prefix(&self.mods).ok().and_then(Path::to_str).ok_or("caminho fora da pasta de mods")?;
        self.n += 1;
        let linha = format!("{}|{}|{rel}\n", self.n, u8::from(tinha));
        self.diario.write_all(linha.as_bytes()).and_then(|()| self.diario.sync_data()).map_err(erro_em(p))?;
        Ok(self.pasta.join(self.n.to_string()))
    }

    fn guardar(&mut self, p: &Path) -> Res<()> {
        let tinha = p.exists();
        let copia = self.anotar(tinha, p)?;
        if tinha { std::fs::rename(p, copia).map_err(erro_em(p)) } else { Ok(()) }
    }

    fn gravar(&mut self, p: &Path, dados: &[u8]) -> Res<()> {
        self.guardar(p)?;
        if let Some(pai) = p.parent() {
            std::fs::create_dir_all(pai).map_err(erro_em(pai))?;
        }
        std::fs::write(p, dados).map_err(erro_em(p))
    }

    /// Um arquivo ou uma pasta inteira.
    fn tirar(&mut self, p: &Path) -> Res<()> {
        if p.exists() { self.guardar(p) } else { Ok(()) }
    }

    fn concluir(mut self) -> Res<()> {
        // Sem o diário não há o que desfazer: ele sai primeiro.
        let p = self.pasta.join("diario.txt");
        std::fs::remove_file(&p).map_err(erro_em(&p))?;
        self.pronta = true;
        Ok(())
    }
}

impl Drop for Mudanca {
    fn drop(&mut self) {
        if self.pronta {
            let _ = std::fs::remove_dir_all(&self.pasta);
        } else {
            let _ = desfazer(&self.mods);
        }
    }
}

fn desfazer(mods: &Path) -> Res<()> {
    let pasta = mods.join(NOSSA).join("desfazer");
    let diario = std::fs::read_to_string(pasta.join("diario.txt")).unwrap_or_default();
    for linha in diario.lines().rev() {
        let mut partes = linha.splitn(3, '|');
        let (Some(n), Some(tinha), Some(rel)) = (partes.next(), partes.next(), partes.next()) else { continue };
        let (copia, p) = (pasta.join(n), mods.join(rel));
        // Anotado e ainda não tirado do lugar: nada mudou.
        if tinha == "1" && !copia.exists() {
            continue;
        }
        if p.is_dir() {
            std::fs::remove_dir_all(&p).map_err(erro_em(&p))?;
        } else if p.exists() {
            std::fs::remove_file(&p).map_err(erro_em(&p))?;
        }
        if tinha == "1" {
            std::fs::rename(&copia, &p).map_err(erro_em(&p))?;
        }
    }
    if pasta.exists() { std::fs::remove_dir_all(&pasta).map_err(erro_em(&pasta)) } else { Ok(()) }
}

// -------------------------------------------------------------------------------------------------------------
// O que está instalado
// -------------------------------------------------------------------------------------------------------------

/// Os arquivos que um carro instalado pelo launcher pôs, a partir da pasta de mods.
fn arquivos_de(mods: &Path, id: &str) -> Option<Vec<PathBuf>> {
    let texto = std::fs::read_to_string(ficha(mods, id).join("arquivos.txt")).ok()?;
    Some(texto.lines().filter(|l| !l.is_empty()).map(|l| mods.join(l)).collect())
}

fn destino(mods: &Path, c: &Carro) -> PathBuf {
    match &c.tipo {
        Tipo::Novo { modelo } => pasta_novos(mods).join(modelo),
        Tipo::Troca { destino, .. } => mods.join("carloader").join(destino),
    }
}

fn tem_modelos(pasta: &Path) -> bool {
    std::fs::read_dir(pasta).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("zft")))))
}

pub fn situacao(mods: &Path, c: &Carro) -> Situacao {
    match arquivos_de(mods, &c.id) {
        Some(a) if a.iter().all(|p| p.is_file()) => Situacao::Instalado,
        Some(_) => Situacao::Incompleto,
        None if tem_modelos(&destino(mods, c)) => Situacao::PorFora,
        None => Situacao::Livre,
    }
}

pub fn tem_carloader(mods: &Path) -> bool {
    mods.join("carloader.dll").is_file()
}

/// Uma lista mudada por fora (o instalador do autor de outro carro) passa a ser a base, com os carros do launcher que
/// já estavam nela: daí em diante não dá mais para separar um do outro.
fn acertar_base(mods: &Path) -> Res<()> {
    let atuais = ler_listas(&pasta_novos(mods))?;
    let anotado = std::fs::read_to_string(feitas(mods)).unwrap_or_default();
    if resumo(&atuais) == anotado {
        return Ok(());
    }
    let base = mods.join(NOSSA).join("base");
    if base.exists() {
        std::fs::remove_dir_all(&base).map_err(erro_em(&base))?;
    }
    if atuais.contains_key(REGISTRO) {
        std::fs::create_dir_all(&base).map_err(erro_em(&base))?;
        for (nome, d) in &atuais {
            std::fs::write(base.join(nome), d).map_err(erro_em(&base))?;
        }
        for (_, p) in subpastas(&mods.join(NOSSA).join("carros")) {
            if !ler_listas(&p)?.is_empty() {
                std::fs::remove_dir_all(&p).map_err(erro_em(&p))?;
            }
        }
    }
    std::fs::write(feitas(mods), resumo(&atuais)).map_err(erro_em(mods))
}

/// As listas com a base, os carros já instalados (menos `sem`) e as de um carro que está entrando.
fn refazer(mods: &Path, sem: Option<&str>, entrando: Option<&Listas>) -> Res<Listas> {
    let nossa = mods.join(NOSSA);
    let mut partes = vec![ler_listas(&nossa.join("base"))?];
    for (id, p) in subpastas(&nossa.join("carros")) {
        if sem != Some(id.as_str()) {
            partes.push(ler_listas(&p)?);
        }
    }
    partes.extend(entrando.cloned());
    partes.retain(|l| !l.is_empty());
    // Quem traz todas vem antes: as outras só acrescentam.
    partes.sort_by_key(|l| !l.contains_key(NOMES));
    let mut juntas = Listas::new();
    for parte in partes {
        for (nome, d) in parte {
            let nova = match juntas.get(&nome) {
                None => d,
                Some(atual) => match nome.as_str() {
                    REGISTRO => juntar_registro(atual, &d)?,
                    NOMES => juntar_nomes(atual, &d)?,
                    DIRECAO => juntar_direcao(atual, &d)?,
                    _ => juntar_grupo(atual, &d)?,
                },
            };
            juntas.insert(nome, nova);
        }
    }
    Ok(juntas)
}

/// O Car Loader só entrega o registro ao jogo se houver um carro novo.
fn precisa_de_um_novo(l: &Listas) -> bool {
    l.contains_key(REGISTRO) && !l.contains_key(NOMES)
}

fn gravar_listas(m: &mut Mudanca, novas: &Listas) -> Res<()> {
    let pasta = pasta_novos(&m.mods);
    let antes = ler_listas(&pasta)?;
    for (nome, d) in novas {
        if antes.get(nome) != Some(d) {
            m.gravar(&pasta.join(nome), d)?;
        }
    }
    for nome in antes.keys().filter(|n| !novas.contains_key(*n)) {
        m.tirar(&pasta.join(nome))?;
    }
    let f = feitas(&m.mods);
    m.gravar(&f, resumo(novas).as_bytes())
}

fn gravar_menu(m: &mut Mudanca, tirar: Option<&str>, por: Option<&str>) -> Res<()> {
    let p = m.mods.join(MENU);
    let texto = std::fs::read_to_string(&p).unwrap_or_default();
    let mut linhas: Vec<&str> = texto.lines().filter(|l| Some(l.trim()) != tirar).collect();
    if let Some(l) = por.filter(|l| !linhas.iter().any(|x| x.trim() == *l)) {
        linhas.push(l);
    }
    let novo: String = linhas.iter().flat_map(|l| [*l, "\r\n"]).collect();
    if novo == texto {
        Ok(())
    } else if novo.is_empty() {
        m.tirar(&p)
    } else {
        m.gravar(&p, novo.as_bytes())
    }
}

// -------------------------------------------------------------------------------------------------------------
// O pacote do autor
// -------------------------------------------------------------------------------------------------------------

/// Uma pasta temporária que some no fim.
struct Temporaria(PathBuf);
impl Drop for Temporaria {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// O que abre um `.rar`, tentado nesta ordem: no Windows, o `tar.exe` que vem nele; no Linux, o que a distribuição tiver.
/// Todos rodam na pasta de destino, com o pacote na de cima.
fn abridores() -> Vec<Command> {
    #[cfg(windows)]
    {
        let raiz = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let mut c = Command::new(PathBuf::from(raiz).join(r"System32\tar.exe"));
        c.args(["-xf", r"..\p.rar"]);
        vec![c]
    }
    #[cfg(not(windows))]
    [
        ("bsdtar", &["-xf", "../p.rar"][..]),
        ("7z", &["x", "-y", "-bd", "../p.rar"]),
        ("7zz", &["x", "-y", "-bd", "../p.rar"]),
        ("unrar", &["x", "-y", "-idq", "../p.rar"]),
        ("unar", &["-q", "-D", "../p.rar"]),
    ]
    .map(|(programa, args)| {
        let mut c = Command::new(programa);
        c.args(args);
        c
    })
    .into()
}

fn abrir_rar(dentro: &Path) -> Res<()> {
    let mut falha = None;
    for mut c in abridores() {
        crate::sistema::sem_janela(&mut c);
        match c.current_dir(dentro).stdin(std::process::Stdio::null()).output() {
            Ok(r) if r.status.success() => return Ok(()),
            Ok(r) => falha = Some(String::from_utf8_lossy(&r.stderr).trim().to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => falha = Some(e.to_string()),
        }
        // O que um deles deixou pela metade não se mistura com o do próximo.
        std::fs::remove_dir_all(dentro).and_then(|()| std::fs::create_dir_all(dentro)).map_err(erro_em(dentro))?;
    }
    Err(match falha {
        Some(e) => format!("não deu para abrir o .rar: {e}"),
        None if cfg!(windows) => "este Windows não abre .rar: atualize o Windows e tente de novo".to_owned(),
        None => "falta um programa que abra .rar: instale o bsdtar (libarchive) ou o 7-Zip e tente de novo".to_owned(),
    })
}

/// Abre o `.zip` aqui mesmo e o `.rar` com o programa do sistema. Nada do que está dentro é executado.
pub(super) fn abrir_pacote(dados: &[u8]) -> Res<Vec<(String, Vec<u8>)>> {
    if dados.starts_with(b"PK") {
        return setup::ler_zip(dados);
    }
    let nome = format!("acontese-carro-{}-{:x}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos()));
    let temp = Temporaria(std::env::temp_dir().join(nome));
    let dentro = temp.0.join("d");
    std::fs::create_dir_all(&dentro).map_err(erro_em(&dentro))?;
    std::fs::write(temp.0.join("p.rar"), dados).map_err(erro_em(&temp.0))?;
    abrir_rar(&dentro)?;
    let mut saida = Vec::new();
    let mut pilha = vec![(String::new(), dentro)];
    while let Some((pre, pasta)) = pilha.pop() {
        for e in std::fs::read_dir(&pasta).map_err(erro_em(&pasta))?.flatten() {
            let nome = format!("{pre}{}", e.file_name().to_string_lossy());
            let tipo = e.file_type().map_err(erro_em(&pasta))?;
            if tipo.is_dir() {
                pilha.push((format!("{nome}/"), e.path()));
            } else if tipo.is_file() {
                saida.push((nome, std::fs::read(e.path()).map_err(erro_em(&e.path()))?));
            }
        }
    }
    Ok(saida)
}

/// Os arquivos de uma pasta do pacote, sem entrar nas subpastas.
fn da_pasta<'a>(pacote: &'a [(String, Vec<u8>)], pasta: &str) -> Vec<(&'a str, &'a [u8])> {
    let pre = format!("{pasta}/");
    pacote.iter().filter_map(|(n, d)| Some((n.strip_prefix(&pre)?, &d[..]))).filter(|(n, _)| !n.is_empty() && !n.contains(['/', '\\', ':'])).collect()
}

/// O registro do jogo com os itens do carro, feito do arquivo do jogo e da diferença do pacote.
fn montar_catalogo(jogo: &Path, k: &Catalogo, pacote: &[(String, Vec<u8>)], guia: [u8; 16]) -> Res<Vec<u8>> {
    let outra = || "este carro só funciona com o jogo na versão 1.0.2.1 sem mudanças nos arquivos".to_owned();
    let delta = &pacote.iter().find(|(n, _)| *n == k.delta).ok_or("falta um arquivo no pacote do carro")?.1;
    if delta.len() != k.tamanho {
        return Err(outra());
    }
    let p = jogo.join(&k.arquivo);
    let mut d = vec![0; k.tamanho];
    let mut f = std::fs::File::open(&p).map_err(|e| format!("não deu para ler {}: {e}", p.display()))?;
    f.seek(SeekFrom::Start(k.lugar)).and_then(|_| f.read_exact(&mut d)).map_err(|_| outra())?;
    d.iter_mut().zip(delta).for_each(|(a, b)| *a ^= b);
    let mut img = vec![0; 64 << 20];
    let (lidos, rc) = zlib_rs::decompress_slice(&mut img, &d, zlib_rs::InflateConfig { window_bits: 15 });
    let lidos = lidos.len();
    img.truncate(lidos);
    if rc != zlib_rs::ReturnCode::Ok || sha256_hex(&img) != k.sha256 {
        return Err(outra());
    }
    Registro::da_imagem(guia, img)?.gravar()
}

// -------------------------------------------------------------------------------------------------------------
// Instalar e remover
// -------------------------------------------------------------------------------------------------------------

/// O Car Loader oficial, da página do autor dele, se ainda não há um.
pub fn instalar_carloader(mods: &Path, c: &Carloader, cancelar: &AtomicBool) -> Res<()> {
    let destino = mods.join("carloader.dll");
    if destino.is_file() {
        return Ok(());
    }
    let zip = net::baixar_pequeno(&c.url, cancelar).map_err(|e| format!("não deu para baixar o Car Loader: {e}"))?;
    let arquivos = setup::ler_zip(&zip).map_err(|e| format!("o pacote do Car Loader veio com problema: {e}"))?;
    let dll = arquivos.iter().find(|(n, d)| n.rsplit('/').next() == Some("carloader.dll") && sha256_hex(d) == c.sha256);
    let dll = &dll.ok_or("o Car Loader baixado não é o que foi conferido: nada foi instalado")?.1;
    std::fs::create_dir_all(mods).map_err(erro_em(mods))?;
    let novo = mods.join("carloader.dll.novo");
    std::fs::write(&novo, dll).and_then(|()| std::fs::rename(&novo, &destino)).map_err(erro_em(&destino))
}

pub fn instalar(mods: &Path, jogo: &Path, c: &Carro, dados: &[u8]) -> Res<()> {
    if !c.confere(dados) {
        return Err(format!("este não é o arquivo do {} que foi conferido (o autor pode ter lançado outra versão)", c.nome));
    }
    // O Car Loader não abre um caminho com acento nem um muito comprido.
    if mods.to_str().is_none_or(|t| !t.is_ascii() || t.len() > 150) {
        return Err("a pasta do launcher tem acento ou é comprida demais: instale numa pasta simples, como C:\\Jogos\\Acontese".to_owned());
    }
    desfazer(mods)?;
    match situacao(mods, c) {
        Situacao::Livre => {}
        Situacao::Incompleto => remover(mods, c)?,
        Situacao::Instalado | Situacao::PorFora => return Err(format!("o {} já está instalado", c.nome)),
    }
    let nossa = mods.join(NOSSA);
    std::fs::create_dir_all(&nossa).map_err(erro_em(&nossa))?;
    if !feitas(mods).exists() {
        std::fs::write(feitas(mods), "").map_err(erro_em(&nossa))?;
    }
    acertar_base(mods)?;

    let pacote = abrir_pacote(dados)?;
    let falta = || format!("faltam arquivos no pacote do {}", c.nome);
    let destino = destino(mods, c);
    let (arquivos, listas, menu) = match &c.tipo {
        Tipo::Novo { modelo } => {
            let arquivos = da_pasta(&pacote, &format!("{}/{modelo}", c.pasta));
            let tem = |n: &str| arquivos.iter().any(|(a, _)| a.eq_ignore_ascii_case(n));
            let completo = MODELOS.iter().all(|s| tem(&format!("{modelo}{s}.zft"))) && FICHAS.iter().all(|f| tem(&format!("{f}.zmt"))) && tem("car.txt");
            let listas: Listas = da_pasta(&pacote, &c.pasta).into_iter().filter(|(n, _)| n.ends_with(".zmt")).map(|(n, d)| (n.to_ascii_lowercase(), d.to_vec())).collect();
            if !completo || FIXAS.iter().any(|f| !listas.contains_key(*f)) || listas.len() <= FIXAS.len() {
                return Err(falta());
            }
            conferir_novos(mods)?;
            (arquivos, listas, None)
        }
        Tipo::Troca { menu, catalogo, .. } => {
            let arquivos: Vec<_> = da_pasta(&pacote, &c.pasta).into_iter().filter(|(n, _)| n.ends_with(".zft")).collect();
            if arquivos.is_empty() {
                return Err(falta());
            }
            let nomes: BTreeSet<String> = arquivos.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
            if let Some(outra) = quem_troca(mods, &nomes) {
                return Err(format!("a pasta {outra} já troca o mesmo carro do jogo: tire ela antes"));
            }
            let mut listas = Listas::new();
            if let Some(k) = catalogo {
                let atual = std::fs::read(pasta_novos(mods).join(REGISTRO)).map_err(|_| precisa(c))?;
                let guia = atual.get(..16).and_then(|g| g.try_into().ok()).ok_or_else(|| precisa(c))?;
                listas.insert(REGISTRO.to_owned(), montar_catalogo(jogo, k, &pacote, guia)?);
            }
            (arquivos, listas, Some(menu.as_str()))
        }
    };

    let novas = refazer(mods, None, Some(&listas))?;
    if precisa_de_um_novo(&novas) {
        return Err(precisa(c));
    }
    let mut m = Mudanca::nova(mods)?;
    let mut postos = String::new();
    for (nome, d) in arquivos {
        let p = destino.join(nome.to_ascii_lowercase());
        m.gravar(&p, d)?;
        postos += &format!("{}\n", p.strip_prefix(mods).ok().and_then(Path::to_str).ok_or("caminho inválido")?);
    }
    let ficha = ficha(mods, &c.id);
    for (nome, d) in &listas {
        m.gravar(&ficha.join(nome), d)?;
    }
    m.gravar(&ficha.join("arquivos.txt"), postos.as_bytes())?;
    gravar_menu(&mut m, None, menu)?;
    // O menu do Car Loader fica desligado: o Mod Menu Indiano já mostra os carros.
    let do_carloader = mods.join("carloader").join("menu.txt");
    if !do_carloader.exists() {
        m.gravar(&do_carloader, MENU_DESLIGADO)?;
    }
    gravar_listas(&mut m, &novas)?;
    m.concluir()
}

fn precisa(c: &Carro) -> String {
    format!("o {} só funciona com o Vectra ou o Jetta instalado: instale um deles antes", c.nome)
}

/// Uma pasta de carro novo que não está em lista nenhuma trava as outras.
fn conferir_novos(mods: &Path) -> Res<()> {
    let pasta = pasta_novos(mods);
    if pasta.join(REGISTRO).exists() {
        return Ok(());
    }
    match subpastas(&pasta).iter().find(|(_, p)| tem_modelos(p) || p.join("car.txt").exists()) {
        Some((n, _)) => Err(format!("a pasta mods\\carloader\\new\\{n} é de um carro instalado pela metade: tire ela antes")),
        None => Ok(()),
    }
}

/// A pasta do Car Loader que já tem um destes arquivos.
fn quem_troca(mods: &Path, nomes: &BTreeSet<String>) -> Option<String> {
    subpastas(&mods.join("carloader")).into_iter().filter(|(n, _)| !n.eq_ignore_ascii_case("new")).find_map(|(n, p)| {
        let bate = std::fs::read_dir(p).ok()?.flatten().any(|e| nomes.contains(&e.file_name().to_string_lossy().to_ascii_lowercase()));
        bate.then_some(n)
    })
}

/// Tira só o que o launcher pôs.
pub fn remover(mods: &Path, c: &Carro) -> Res<()> {
    desfazer(mods)?;
    let arquivos = arquivos_de(mods, &c.id).ok_or_else(|| format!("o {} não foi instalado pelo launcher: tire os arquivos dele pela pasta de mods", c.nome))?;
    let com_listas = !ler_listas(&ficha(mods, &c.id))?.is_empty();
    if com_listas {
        acertar_base(mods)?;
        if arquivos_de(mods, &c.id).is_none() {
            return Err(format!("outro instalador mudou a lista de carros depois do {}: agora só dá para tirar os dois juntos, apagando a pasta mods\\carloader\\new", c.nome));
        }
    }
    let novas = refazer(mods, Some(&c.id), None)?;
    if com_listas && precisa_de_um_novo(&novas) {
        return Err("outro carro instalado (como a Trailblazer) precisa deste: remova o outro antes".to_owned());
    }
    let mut m = Mudanca::nova(mods)?;
    if com_listas {
        gravar_listas(&mut m, &novas)?;
    }
    for p in &arquivos {
        m.tirar(p)?;
    }
    if let Tipo::Troca { menu, .. } = &c.tipo {
        gravar_menu(&mut m, Some(menu), None)?;
    }
    m.tirar(&ficha(mods, &c.id))?;
    m.concluir()?;
    // Só sai se ficou vazia: o que mais houver nela não é nosso.
    let _ = std::fs::remove_dir(destino(mods, c));
    let _ = std::fs::remove_dir(pasta_novos(mods));
    Ok(())
}
