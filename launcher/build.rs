// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Metadados de versão do executável, compilados pelo Windows SDK.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icone/icone.ico");
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-env-changed=ProgramFiles(x86)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // As DLLs do próprio executável vêm só de System32: ele roda como administrador na correção da janela de 8 GB,
    // e a pasta do jogo costuma ter dxgi.dll e afins de mods.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let versao = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let partes: Vec<u32> = versao.split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    let numero = |i: usize| partes.get(i).copied().unwrap_or(0);
    let (a, b, c) = (numero(0), numero(1), numero(2));
    let saida = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let rc = saida.join("acontese.rc");
    // Só ASCII no .rc (o rc.exe lê na página de código do sistema).
    let texto = format!(
        r#"1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041604B0"
    BEGIN
      VALUE "CompanyName", "VIctory Brasil"
      VALUE "FileDescription", "Acontese AMD Legacy"
      VALUE "FileVersion", "{versao}"
      VALUE "InternalName", "AconteseAMDLegacy"
      VALUE "LegalCopyright", "GPL-3.0-or-later"
      VALUE "OriginalFilename", "AconteseAMDLegacy.exe"
      VALUE "ProductName", "Acontese AMD Legacy"
      VALUE "ProductVersion", "{versao}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0416, 1200
  END
END
"#
    );
    // Ao lado do .rc e pelo nome: a pasta do projeto pode ter acento.
    let icone = if std::fs::copy("icone/icone.ico", saida.join("icone.ico")).is_ok() { "1 ICON \"icone.ico\"\n" } else { "" };
    if std::fs::write(&rc, format!("{icone}{texto}")).is_err() {
        return;
    }
    let res = saida.join("acontese.res");
    let Some(compilador) = achar_rc() else {
        println!("cargo:warning=rc.exe (Windows SDK) não encontrado: o executável sai sem metadados de versão");
        return;
    };
    let ok = Command::new(&compilador).arg("/nologo").arg("/fo").arg(&res).arg(&rc).current_dir(&saida).status().is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!("cargo:warning=o rc.exe falhou: o executável sai sem metadados de versão");
    }
}

/// O rc.exe do PATH (o vcvars64 põe) ou o do Windows SDK mais novo instalado.
fn achar_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    // Compilando para Windows no Linux: o do LLVM aceita os mesmos argumentos.
    if Command::new("llvm-rc").arg("/?").output().is_ok() {
        return Some(PathBuf::from("llvm-rc"));
    }
    let programas = std::env::var_os("ProgramFiles(x86)")?;
    let base = Path::new(&programas).join("Windows Kits").join("10").join("bin");
    let mut versoes: Vec<PathBuf> = std::fs::read_dir(base)
        .ok()?
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    versoes.sort();
    versoes.pop()
}
