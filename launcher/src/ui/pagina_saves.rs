// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A página Saves: o que há aqui, trazer os de outro port, os que vêm com o launcher e os backups.

use crate::saves::{self, Partida};
use crate::sistema::data_hora;

use super::super::Achado;
use super::super::theme::{EstiloBotao, ic};
use super::{Acao, L, virgula};

/// Quantos saves, resultados da busca e backups cabem em cada lista.
const LINHAS: usize = 6;

/// "Automático · 3,0% do jogo · 23/12/2026 12:31".
fn descrever(p: &Partida) -> String {
    let slot = if p.slot == saves::AUTOMATICO { "Automático".to_owned() } else { format!("Slot {}", p.slot + 1) };
    let feito = p.progresso.map(|f| format!("{}% do jogo", virgula(f.into(), 1)));
    [Some(slot), feito, Some(data_hora(p.quando))].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// O título da partida mais nova e a descrição dela, para uma instalação ou um backup.
fn resumo(p: &Partida) -> String {
    format!("{} · {}", p.titulo, descrever(p))
}

pub fn pagina(l: &mut L) {
    let (est, ocupado) = (l.est, l.est.ocupado());
    let foto = &est.foto;

    let mostradas = foto.partidas.len().min(LINHAS);
    l.secao(ic::SALVAR, "Seus saves", mostradas.max(1) + 1);
    if foto.partidas.is_empty() {
        l.linha("Nenhum save aqui ainda", "Os seus aparecem depois da primeira partida. Já jogava em outro port? Traga os seus logo abaixo", None, 0.0);
    }
    for p in &foto.partidas[..mostradas] {
        l.linha(&p.titulo, &descrever(p), None, 0.0);
    }
    let pasta = est.cfg.data_path();
    let pasta = pasta.to_string_lossy();
    l.acao("Pasta dos saves", &pasta, ic::PASTA, "Abrir pasta", EstiloBotao::Secundario, Acao::AbrirPasta(pasta.clone().into_owned()), false);
    l.fim_secao();

    let vazio = Vec::new();
    let achados = est.saves_achados.as_ref().unwrap_or(&vazio);
    let nada = est.saves_achados.is_some() && achados.is_empty();
    let mais = achados.len().saturating_sub(LINHAS);
    l.secao(ic::BAIXAR, "Trazer os seus saves", 3 + achados.len().min(LINHAS) + usize::from(nada || mais > 0));
    l.acao(
        "Procurar neste computador",
        "Acha os saves do larp, VIctory, vodka, Darner, LMScenova e das versões antigas do Acontese. Só lê: nada é mudado",
        ic::SYNC,
        "Procurar",
        EstiloBotao::Destaque,
        Acao::ProcurarSaves,
        ocupado,
    );
    if nada {
        l.linha("Nenhum save encontrado", "Se você sabe onde estão, escolha a pasta ou o arquivo aqui embaixo", None, 0.0);
    }
    for Achado { origem, port, ultima } in achados.iter().take(LINHAS) {
        let titulo = format!("{port} · {}", resumo(ultima));
        l.acao(&titulo, &saves::legivel(origem), "", "Importar", EstiloBotao::Secundario, Acao::ImportarDe(origem.clone()), ocupado);
    }
    if mais > 0 {
        let titulo = if mais == 1 { "Há saves em mais 1 lugar".to_owned() } else { format!("Há saves em mais {mais} lugares") };
        l.linha(&titulo, "Estes são os mais novos. Para trazer outro, escolha a pasta dele", None, 0.0);
    }
    l.acao("Escolher uma pasta", "A pasta da outra instalação, a de dados dela ou a dos saves", ic::PASTA, "Escolher…", EstiloBotao::Secundario, Acao::ImportarSaves, ocupado);
    l.acao("Escolher um arquivo", "Um .zip com os saves, como o pessoal costuma compartilhar", ic::PACOTE, "Escolher .zip…", EstiloBotao::Secundario, Acao::ImportarZip, ocupado);
    l.fim_secao();

    l.secao(ic::ESTRELA, "Saves prontos", saves::PRONTOS.len());
    for (i, (_, nome, texto)) in saves::PRONTOS.into_iter().enumerate() {
        l.acao(nome, texto, ic::PLAY, "Usar este", EstiloBotao::Secundario, Acao::UsarPronto(i), ocupado);
    }
    l.fim_secao();

    if !foto.backups.is_empty() {
        let mais = foto.backups.len() > LINHAS;
        l.secao(ic::VOLTAR, "Backups", foto.backups.len().min(LINHAS) + usize::from(mais));
        for (origem, quando, ultima) in foto.backups.iter().take(LINHAS) {
            l.acao(&format!("Backup de {}", data_hora(*quando)), &ultima.as_ref().map_or_else(|| "Sem partida salva".to_owned(), resumo), "", "Restaurar este", EstiloBotao::Secundario, Acao::ImportarDe(origem.clone()), ocupado);
        }
        if mais {
            l.linha("Há backups mais antigos", "Estão na pasta dos saves. Para voltar a um deles, use Escolher uma pasta", None, 0.0);
        }
        l.fim_secao();
    }

    l.nota("Trazer um save troca os que estão aqui: eles vão para um backup e dá para voltar a eles aqui mesmo. Se o jogo não abrir direto nele, escolha carregar jogo no menu.");
}
