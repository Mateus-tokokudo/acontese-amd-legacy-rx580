# Histórico de alterações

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
