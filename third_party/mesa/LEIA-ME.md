# RADV ajustado para a RX 580 no Linux

O driver Vulkan livre da AMD (Mesa 26.3.3) com as nossas mudanças para a RX 580. O lançador o usa só no processo do jogo: nada é instalado no sistema. Não é uma versão oficial do Mesa e não passou por teste de conformidade.

## Compilar

~~~sh
./compilar.sh <pasta de trabalho>
~~~

O script baixa o Mesa, a libdrm e a libxcb dos endereços oficiais, confere o SHA-256 de cada um, aplica `radv-acontese.patch` e compila só o driver. A libdrm e as partes `dri3` e `present` da libxcb vão dentro dele, sem mudanças, porque as de várias distribuições são velhas demais. O começo dele lista o que o sistema precisa ter. `glibc_antiga.c` e `glibc_antiga.h` deixam o resultado rodar em distribuições com glibc 2.35 ou mais nova. O processador precisa de AVX2.

## O que muda

- **Memória:** a memória das listas de comandos fica guardada para o próximo uso e as liberações são juntadas, em vez de ir ao kernel uma a uma. O que ficou guardado é solto quando a placa é fechada.
- **Barreiras:** esperas mais leves entre passes quando nada precisa ser refeito.
- **Desenho:** a profundidade de reaproveitamento de vértices e a divisão dos desenhos indiretos entre as duas unidades de geometria foram escolhidas medindo este jogo.
- **Compilador (ACO):** recalcula valores simples e guarda parte deles na memória em vez de ocupar registradores, para caberem mais ondas ao mesmo tempo nos shaders grandes.
- **Diagnóstico:** contadores e tempos por passe, desligados por padrão.

Quase tudo só age com as variáveis `RADV_NOITE_*`, que o lançador liga (`launcher/src/radv_linux.rs`).

O driver foi testado só na RX 580 2048SP (`6FDF`). A licença é a do Mesa (MIT), também para as nossas mudanças. Avisos em `pacote/licencas/Mesa-RADV-linux-LICENSES.txt`, no ZIP de fontes.
