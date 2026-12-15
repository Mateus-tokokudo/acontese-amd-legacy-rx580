# Histórico de alterações

## 0.2.0 em revisão

### Motor e estabilidade

- Chaves de ambiente estritamente de log (`VKD3D_LOG_FILE`, `VKD3D_DEBUG`) passaram a ser ignoradas na identidade do manifesto de pipelines aquecidos (`warm-manifest-v1.bin`), evitando recompilação fria ao alternar pastas de log entre sessões.
- Melhorias de estabilidade sob captura de tela (OBS) e ajuste de barreiras opcionais para reduzir picos de quadro e quedas de driver na RX 580.

### Lançador

- Dois perfis RX 580 destravados e selecionáveis na tela inicial e no assistente:
  - **Onda 3 RX 580 Desempenho** (`rx580_o3_desempenho`): 1280×720, DittoSR em Ultra Desempenho e barreira otimizada, priorizando estabilidade e maior FPS (~17,7–18,2 FPS na cidade e na praia na instalação de referência).
  - **Onda 2 RX 580 Qualidade** (`rx580_o2_qualidade`): 1280×720, DittoSR em Desempenho, priorizando nitidez e detalhes visuais (~16,1–16,9 FPS na instalação de referência).
- Migração automática de configurações novas ou marcadas com o perfil `rx580` anterior para **Onda 3 RX 580 Desempenho**.

## 0.1.0 em revisão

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
