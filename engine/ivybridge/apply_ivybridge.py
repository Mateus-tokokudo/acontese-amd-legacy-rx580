#!/usr/bin/env python3
"""Aplica o tradutor Ivy Bridge (AVX2/FMA/BMI -> AVX1) na arvore do motor.

Uso:
    python3 apply_ivybridge.py <pasta engine do ZIP de fontes>

O repositorio guarda o lancador e os patches; o motor completo vem no
`acontese-amd-legacy-vX.Y.Z-fontes.zip` de cada release. Este script copia
os arquivos de `overlay/` para dentro de `engine/` e faz as edicoes de
hook com casamento exato de texto: se o contexto mudou numa versao nova,
ele para com erro em vez de aplicar pela metade.

Tradutor: porte do unlarp-ivybridge (allydevs0), GPL-3.0, via
vodka-legacy-rx580. Acontese AMD Legacy: Equipe Acontese/baianoleek2,
GPL-3.0-or-later. Esta e uma versao modificada, nao a original.
"""

import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OVERLAY = HERE / "overlay"

COPIES = [
    "apps/larp/src/ivy_bridge.rs",
    "apps/larp/src/ivy_bridge_rewriter.rs",
    "crates/larp-loader/src/ud2_traps.rs",
]

# (arquivo, texto exato, texto novo) -- cada ancora precisa existir 1 vez.
EDITS = [
    (
        "apps/larp/src/main.rs",
        "mod inspect;\n",
        "mod inspect;\nmod ivy_bridge;\nmod ivy_bridge_rewriter;\n",
    ),
    (
        # Hook de partida: traduz exe + DLLs do titulo antes de qualquer
        # thread do titulo rodar (mesmo ponto do vodka-legacy-rx580).
        "apps/larp/src/run.rs",
        "    let late = LateDlls {\n",
        "    // Traduz instrucoes que a CPU nao tem (AVX2/FMA/BMI/LZCNT) no exe\n"
        "    // e nas DLLs do titulo antes de o codigo do titulo executar.\n"
        "    // Em CPU com AVX2 isto e um no-op (deteccao por CPUID).\n"
        "    // SAFETY: imagens mapeadas, hooks postos, nenhuma thread do titulo.\n"
        "    unsafe {\n"
        "        crate::ivy_bridge::install_image(&exe_name, &image)?;\n"
        "        for (name, dll) in &dlls {\n"
        "            crate::ivy_bridge::install_image(name, dll)?;\n"
        "        }\n"
        "    }\n"
        "    let late = LateDlls {\n",
    ),
    (
        # Hook de DLL tardia: traduz antes do DllMain dela.
        "apps/larp/src/run.rs",
        "                    show(name, dll.bind_imports(&resolver, self.policy)?);\n"
        "                    set_image_path(dll.base(), &self.title_dir.join(name));\n",
        "                    show(name, dll.bind_imports(&resolver, self.policy)?);\n"
        "                    set_image_path(dll.base(), &self.title_dir.join(name));\n"
        "                    // SAFETY: DLL recem-mapeada e ligada; DllMain ainda nao rodou.\n"
        "                    unsafe { crate::ivy_bridge::install_image(name, dll)? };\n",
    ),
    (
        "crates/larp-loader/src/lib.rs",
        "mod tls;\n",
        "mod tls;\nmod ud2_traps;\n",
    ),
    (
        "crates/larp-loader/src/lib.rs",
        "pub use tls::title_tls_index;\n",
        "pub use tls::{CodeSlab, patch_code, title_tls_index};\n"
        "pub use ud2_traps::register_ud2_traps;\n",
    ),
    (
        # O rewriter emite instrucoes com o encoder do iced-x86.
        "Cargo.toml",
        'iced-x86 = { version = "1.22.0", default-features = false, '
        'features = ["std", "decoder", "instr_info"] }',
        'iced-x86 = { version = "1.22.0", default-features = false, '
        'features = ["std", "decoder", "encoder", "instr_info"] }',
    ),
]


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    engine = Path(sys.argv[1]).resolve()
    if not (engine / "apps/larp/src/run.rs").is_file():
        print(f"erro: {engine} nao parece a pasta engine/ do ZIP de fontes")
        return 1

    # 1) Arquivos novos do tradutor.
    for rel in COPIES:
        dst = engine / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(OVERLAY / rel, dst)
        print(f"copiado  {rel}")

    # 2) CodeSlab + patch_code no fim do tls.rs (o near_block ja existe la).
    tls = engine / "crates/larp-loader/src/tls.rs"
    text = tls.read_text(encoding="utf-8")
    if "pub struct CodeSlab" not in text:
        snippet = (OVERLAY / "crates/larp-loader/src/code_slab_append.rs.txt").read_text(
            encoding="utf-8"
        )
        tls.write_text(text.rstrip("\n") + "\n\n" + snippet, encoding="utf-8")
        print("anexado  crates/larp-loader/src/tls.rs (CodeSlab + patch_code)")
    else:
        print("ok       crates/larp-loader/src/tls.rs ja tem CodeSlab")

    # 3) Hooks e dependencias, com ancora exata e unica.
    for rel, old, new in EDITS:
        path = engine / rel
        text = path.read_text(encoding="utf-8")
        if new in text:
            print(f"ok       {rel} ja aplicado")
            continue
        count = text.count(old)
        if count != 1:
            print(f"erro: ancora em {rel} aparece {count} vez(es), esperava 1:")
            print(f"  {old!r}")
            print("O motor mudou de versao; ajuste a ancora neste script.")
            return 1
        path.write_text(text.replace(old, new, 1), encoding="utf-8")
        print(f"editado  {rel}")

    print("tradutor Ivy Bridge aplicado.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
