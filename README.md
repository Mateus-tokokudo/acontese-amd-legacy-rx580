# Acontese AMD Legacy

Lançador para Windows x64 e patches para adaptar o motor larp à Radeon RX 580 2048SP (Polaris, 8 GB), uma GPU que não oferece mesh shaders nem DXR. A instalação de referência usou vkd3d-proton e DittoSR. O lançador oferece dois perfis RX 580 calibrados em 1280×720 com geração de quadros desligada: **Onda 3 RX 580 Desempenho** (DittoSR Ultra Desempenho) e **Onda 2 RX 580 Qualidade** (DittoSR Desempenho).

Este repositório reúne o código do lançador, os patches gráficos revisados do motor, o patch do vkd3d-proton e as ferramentas de medição. Para executar o jogo, é necessária uma instalação compatível própria e um motor já instalado.

## O que mudou

- **Renderização em 720p.** Corrigimos o caso em que o cálculo deixava a largura interna exatamente na metade da saída, com a altura alinhada de forma diferente. Na rodada de referência em que 1280×720 resultou em 656×368 internos, não houve quadros brancos nas 344 amostras verificadas.
- **Compatibilidade Polaris.** O motor adapta operações wave32 em hardware wave64 e traduz mesh shaders por compute e vertex shaders. Os patches incluem componentes de vertex pull, viés de textura e composição de HUD. Alguns componentes exigem a integração completa do motor.
- **Lançador.** A edição oferece os perfis **Onda 3 RX 580 Desempenho** e **Onda 2 RX 580 Qualidade** (com migração automática do perfil `rx580` anterior), mantém os ajustes gráficos do F10 e remove a integração com mod menus e treinadores. O lançador obtém a identidade do título a partir do manifesto local e migra a configuração de `AconteseNvidia.toml` para `AconteseAMDLegacy.toml` ao salvar.
- **Atualizações.** O atualizador permanece desativado enquanto a distribuição é preparada.

[Histórico detalhado](CHANGELOG.md) · [Patches gráficos](engine/patches/README.md)

## Desempenho de referência

- **v0.2.0 (14–15/12/2026):** Na RX 580 2048SP de 8 GB em 1280×720 (com OBS aberto na instalação de referência, sem `DEVICE_LOST`):
  - **Onda 3 RX 580 Desempenho** (DittoSR Ultra Desempenho): cerca de **17,7 FPS** na cidade (p95 59,9 ms, 0% > 66,7 ms) e **17,9 FPS** na praia (p95 60,2 ms, 0% > 66,7 ms); até **18,15 FPS** em ensaio isolado na cidade.
  - **Onda 2 RX 580 Qualidade** (DittoSR Desempenho): cerca de **16,1 FPS** na cidade e **16,9 FPS** na praia.
- **v0.1.0 (12/12/2026):** Cerca de **15–16 FPS renderizados** na cidade a 1280×720, com FSR em Desempenho e SplitCam fechado (10–11,5 FPS com SplitCam aberto). São medições da instalação de referência.

## Compilar o lançador

Use Windows x64, Rust com o toolchain indicado no projeto, Visual Studio Build Tools com C++ e Windows SDK com `rc.exe` no PATH. A partir da raiz:

~~~powershell
cargo build --locked --release --manifest-path launcher/Cargo.toml
cargo test --locked --release --manifest-path launcher/Cargo.toml
~~~

O binário se chama `AconteseAMDLegacy.exe`. Os patches do motor têm uma base LarpCity AMD 1.2.4 documentada separadamente. [Configuração](docs/configuracao.md) · [Como aplicar os patches](engine/patches/README.md)

## Créditos

- **AconteseNvidia 1.3.0**, de **baianoleek** e **badDevelopper**, é a base do lançador.
- **larp / LarpCity**, creditado no lançador a **gamingwithhomie** e contribuidores, fornece a base do motor, na linhagem do **larp de CNF** e do **VIctory de Marvisak**. Os créditos herdados atribuem melhorias de interface e compatibilidade ao **Darner de tyr0nsur**.
- **LMScenova-Larp** e **victory-rx580** são as referências para compatibilidade com Polaris. O trabalho local também consultou e adaptou componentes do **vodka**.
- **vkd3d-proton**, **DXVK**, **AMD FidelityFX / FSR**, **AMD D3D12 Memory Allocator**, **NVIDIA Image Scaling** e **roxmltree** são creditados com suas licenças e notas de procedência. [Procedência e licenças por componente](PROVENANCE.md)

O lançador e os patches derivados do larp seguem GPL-3.0-or-later. O patch do vkd3d-proton segue a licença do componente de origem. [Licença principal](LICENSE)
