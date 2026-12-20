# Histórico de alterações

## 0.3.0

### Motor

- Shaders mais leves na RX 580: nova forma de tradução (`LARP_LEGACY_FORM=4`) que tira proteções desnecessárias de multiplicação. Medida na cidade em 1080p, baixou o quadro em cerca de 3,4 ms. Os shaders de água mantêm a proteção completa.
- Malha por vertex shader com buffer de índices (`LARP_MESH_VS=2`, `LARP_MESH_IB`, `LARP_MESH_BATCH`) no lugar de parte do trabalho em compute.
- Controle de passes por fase (`LARP_PHASE_RATE`), nível 6 de reflexos (`LARP_RT_SKIP_DEAD=6`) e preparo de pipelines a frio com limite de espera.
- vkd3d-proton recompilado com leitura opcional de estatísticas de shader da AMD, desligada por padrão.

### Lançador

- Perfil **RX 580 Qualidade (1080p)**, agora o padrão: 1920×1080, DittoSR Balanced, streaming de 3000 MB. Substitui o "Onda 2" de 720p, que migra sozinho. O "Onda 3" passa a se chamar **RX 580 Desempenho (720p)**.
- O ZIP pode ser extraído na pasta do jogo: o lançador acha o jogo e o motor e dispensa o assistente.
- Motor, saves, cache e logs ficam na subpasta `AconteseAMDLegacy`, sem se misturar com a pasta `data` do jogo. A pasta pode mudar de lugar depois do primeiro uso.
- Ao atualizar da 0.2.0, os saves continuam onde estavam e o cache de shaders recomeça, para não reaproveitar shaders do motor anterior.
- Aviso ao abrir quando a pasta não permite gravação.
- Executável de início direto em Configurações > Atalhos.
- "Preparar shaders" usa o mesmo ambiente e as mesmas opções do botão Jogar. Antes, o cache feito ali podia não servir para o jogo.
- O lançador não depende mais das DLLs do Visual C++.

### Limitações conhecidas

- Travamentos intermitentes do driver na placa de referência, sem causa encontrada.
- Em algumas sessões aparecem defeitos na superfície da água.
- O perfil de 720p não foi remedido com este motor.

## 0.2.0

### Motor e estabilidade

- Chaves de ambiente estritamente de log (`VKD3D_LOG_FILE`, `VKD3D_DEBUG`) passaram a ser ignoradas na identidade do manifesto de pipelines aquecidos (`warm-manifest-v1.bin`), evitando recompilação fria ao alternar pastas de log entre sessões.
- Melhorias de estabilidade sob captura de tela (OBS) e ajuste de barreiras opcionais para reduzir picos de quadro e quedas de driver na RX 580.

### Lançador

- Dois perfis RX 580 destravados e selecionáveis na tela inicial e no assistente:
  - **Onda 3 RX 580 Desempenho** (`rx580_o3_desempenho`): 1280×720, DittoSR em Ultra Desempenho e barreira otimizada, priorizando estabilidade e maior FPS (~17,7–18,2 FPS na cidade e na praia na instalação de referência).
  - **Onda 2 RX 580 Qualidade** (`rx580_o2_qualidade`): 1280×720, DittoSR em Desempenho, priorizando nitidez e detalhes visuais (~16,1–16,9 FPS na instalação de referência).
- Migração automática de configurações novas ou marcadas com o perfil `rx580` anterior para **Onda 3 RX 580 Desempenho**.

## 0.1.0

### Compatibilidade gráfica

- Ajuste no cálculo da resolução interna que corrige a tela branca observada no caso de largura em meia escala e altura alinhada de forma diferente.
- Compatibilidade de operações wave32 em hosts wave64 e componentes para converter mesh shaders em compute e vertex shaders.
- RCAS para nitidez do FSR, com tratamento da faixa HDR e de valores não finitos.
- Componentes de viés de textura e composição do HUD no MVFG. Ajustes experimentais ainda dependem de validação separada.

### Lançador

- Perfil RX 580 com 1280×720, FSR em Desempenho e geração de quadros desligada.
- Gráficos e configurações F10 preservados. Retirados o gerenciador de mods, o carregamento automático de mods e a ponte de controle de treinadores.
- Executável e atalhos com o nome Acontese AMD Legacy. A configuração antiga continua disponível após salvar no novo TOML.
- Identificação da instalação do título pelo manifesto local. Os arquivos de arte e o ícone herdado não são necessários ao build.
- Atualizador automático e instalação de pacotes pelo aplicativo permanecem desativados.
