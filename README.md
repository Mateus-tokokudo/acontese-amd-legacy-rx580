# Acontese AMD Legacy

O Acontese AMD Legacy reúne uma camada de compatibilidade em Rust e um lançador para Windows. O alvo atual é a AMD Radeon RX 580 2048SP (Polaris, 8 GB), sem mesh shaders nem ray tracing em hardware, com o vkd3d-proton. O único perfil selecionável no lançador é **RX 580**. A aba Gráficos e os ajustes do F10 fazem parte da edição. A integração com mod menus foi removida.

## Desempenho observado

Em 12/12/2026, a configuração de referência apresentou cerca de **15–16 FPS renderizados** na cidade a 1280×720, com FSR em Desempenho e SplitCam fechado. Na mesma sessão, antes de fechar o SplitCam, a leitura ficava entre **10 e 11,5 FPS**. A taxa varia com a cena e a disponibilidade de GPU e VRAM. A medição é da instalação de referência. O binário de preparação ainda precisa de validação em jogo.

## Compilação da cópia de trabalho

Use Windows x64, Rust com o alvo `x86_64-pc-windows-msvc`, Visual Studio Build Tools com C++, Windows SDK com `rc.exe` e o DirectX Shader Compiler disponível em `PATH` ou por `DXC`. Execute em um terminal de desenvolvedor do Visual Studio, a partir da raiz:

~~~powershell
cargo build --locked --release --manifest-path engine/Cargo.toml -p larp
cargo build --locked --release --manifest-path launcher/Cargo.toml
cargo test --locked --release --manifest-path launcher/Cargo.toml
~~~

O primeiro comando usa a árvore local completa do motor. O Git inclui o lançador e os patches gráficos auditados em `engine/patches/`. Os módulos vinculados a dados do título seguem em revisão para distribuição.

## Configuração

Abra o lançador, selecione a instalação local com `MicrosoftGame.Config` e indique o executável do motor na configuração. Escolha **RX 580** para aplicar 1280×720, FSR em Desempenho e geração de quadros desativada. O estado **Personalizado** registra edições manuais. O guia descreve o nome atual do arquivo de configuração e a proposta de migração. [Configuração do lançador](docs/configuracao.md)

## Limitações

A compatibilidade foi medida na RX 580 2048SP de 8 GB. O carregamento inicial pode demorar por causa da compilação de pipelines. Cenas mais pesadas, pressão de VRAM e aplicativos de captura podem reduzir a taxa de quadros. A tradução em placas sem DXR tem limitações visuais. Os resultados do piloto mesh→vertex ficaram dentro da variação dos controles.

Os arquivos do jogo, saves, imagens pessoais e caches pertencem à instalação do usuário. Consulte os créditos e o estado das dependências no documento de procedência. [Procedência e licenças](PROVENANCE.md)
