# Tradutor Ivy Bridge no Acontese AMD Legacy (CPU sem AVX2)

Versão **modificada** do Acontese AMD Legacy (Equipe Acontese/baianoleek2,
GPL-3.0-or-later), para CPUs pré-Haswell sem AVX2/FMA/BMI — Xeon E5 v2,
Ivy Bridge — com a RX 580 2048SP. Não é a versão original.

## O que é

O motor do Acontese carrega o executável do título e as DLLs dele dentro
do próprio processo. Este overlay adiciona o tradutor binário estático do
**unlarp-ivybridge (allydevs0)**, GPL-3.0, o mesmo já usado e testado em
hardware nos forks `vodka-legacy-rx580` e `victory-rx580-noavx2`:

- Na partida, antes de qualquer thread do título rodar, o exe e cada DLL
  do título são reescritos: instruções AVX2/FMA/BMI1/BMI2/LZCNT/TZCNT
  viram equivalentes AVX1/SSE, no lugar quando cabe, por trampolim numa
  slab executável quando não cabe, e por trap `ud2` emulado nos casos
  raros de instrução curta sem fusão possível.
- DLL carregada depois pelo título passa pelo mesmo caminho, antes do
  `DllMain` dela.
- A detecção é por CPUID: em CPU com AVX2 o tradutor é um no-op e o
  motor se comporta como o original.
- O log mostra uma linha por imagem, por exemplo
  `ivy-bridge     <nome>: N translated (...)`. Se essa linha não
  aparecer numa CPU sem AVX2, o binário rodando não é este.

## Onde o código mora

Este repositório guarda o lançador e os patches; o motor completo vem no
`acontese-amd-legacy-v1.20.0-fontes.zip` de cada release oficial. Por
isso o tradutor fica aqui como overlay + script de aplicação:

- `overlay/apps/larp/src/ivy_bridge.rs` — detecção de CPU e entrada
- `overlay/apps/larp/src/ivy_bridge_rewriter.rs` — o tradutor
- `overlay/crates/larp-loader/src/ud2_traps.rs` — emulação dos traps
- `overlay/crates/larp-loader/src/code_slab_append.rs.txt` — `CodeSlab`
  e `patch_code`, anexados ao `tls.rs` do loader (o `near_block` já
  existe lá)
- `apply_ivybridge.py` — copia o overlay e faz os hooks com casamento
  exato de texto (`main.rs`, `run.rs` partida + DLL tardia, `lib.rs` do
  loader, feature `encoder` do iced-x86). Se o motor mudar de versão e
  uma âncora não casar, o script para com erro em vez de aplicar torto.

## Compilar

Workflow: `ci/build-ivybridge-windows-linux.yml` — **mova para
`.github/workflows/`** para rodar (o GitHub App não escreve lá). Ele
baixa o ZIP de fontes oficial da v1.20.0, confere o SHA-256, aplica o
overlay e compila tudo com `RUSTFLAGS=-C target-cpu=ivybridge`:

- **Motor** (Windows): `AconteseLegacy.exe` + `shader-replace`. É o
  mesmo executável que o lançador Linux roda pelo Proton, então um
  build serve para os dois sistemas.
- **Lançador Windows** e **lançador Linux**: nativos, também sem AVX2,
  para o próprio lançador abrir no Xeon.

Na mão, no Windows:

```powershell
python engine\ivybridge\apply_ivybridge.py <fontes>\engine
cd <fontes>\engine
$env:RUSTFLAGS = '-C target-cpu=ivybridge'
cargo build --locked --release -p larp
```

## Testar

1. Instale o Acontese oficial normalmente (ele põe lançador, motor e
   DLLs na pasta do jogo).
2. Troque o `AconteseLegacy.exe` pelo do artefato
   `acontese-motor-ivybridge-win64` (e a pasta `shader-replace`, se a
   sua for de outra versão). Guarde o original para voltar.
3. Abra pelo lançador e confira no log as linhas `ivy-bridge ...`.
4. No Linux é o mesmo exe trocado; o lançador roda ele pelo Proton.

Avisos honestos:

- O driver RADV ajustado do Acontese (Linux e Windows) exige AVX2; numa
  CPU sem AVX2 o lançador cai para o driver do sistema, então parte do
  ganho de FPS do Acontese não vem junto.
- Sem promessa de FPS: o tradutor resolve o bloqueio de instrução, o
  gargalo de CPU antiga continua.
- Primeira abertura recompila shaders/pipelines como numa troca de
  versão qualquer.
