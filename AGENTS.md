# RT-Vibra — instruções permanentes

Desenvolva um analisador acadêmico de vibração e irregularidades mecânicas. Atue como engenheiro de sistemas embarcados e explique as decisões, os conceitos de RTOS, o processamento de sinais e as medições em cada fase.

## Alvo e escopo

- Use um ESP32 DOIT DevKit V1 com ESP32-WROOM-32 e um GY-521/MPU6050. Use protoboard, jumpers e USB de dados. Todos os indicadores e alertas ficam no dashboard.
- Use Rust para Xtensa com ESP-IDF e FreeRTOS. Use a família `esp-idf-hal`, `esp-idf-svc` e `esp-idf-sys` conforme necessário. Valide versões com fontes oficiais e mantenha as dependências reproduzíveis.
- Use React, TypeScript, Vite, Tailwind CSS e Chart.js no dashboard, com telemetria por WebSocket. Identifique explicitamente qualquer dado simulado usado no desenvolvimento.
- Trabalhe no Windows 11 com PowerShell, VS Code e Git. Inspecione as ferramentas disponíveis antes de instalar. Peça autorização antes de instalações globais, alterações no sistema, adição de componentes físicos ou troca de linguagem/stack.

## Aquisição e processamento

- Siga [a montagem](docs/HARDWARE.md): SDA GPIO21, SCL GPIO22, DATA_RDY GPIO27, AD0 em GND (`0x68`), alimentação em 3V3 e terra comum.
- Adquira os três eixos do acelerômetro a 500 Hz nominais, com faixa de ±4 g e filtro interno de 94 Hz. Valide o barramento antes de operar a 400 kHz.
- Use janela de 512 amostras (1,024 s; espaçamento de bins ≈ 0,977 Hz), remoção de DC e Hann para FFT. Comece com FFT no eixo X e avalie os três eixos após medir custo e memória.
- Preserve RMS, pico, desvio padrão, frequência dominante, amplitude espectral, energia por bandas, impactos, calibração e comparação com referência. Aplique os estados inicialização, calibração, normal, alerta, anomalia e falha do sensor. Monitore também a disponibilidade da telemetria e do WebSocket.
- Valide a FFT no host com entradas conhecidas. Escolha a implementação Rust ou o componente DSP do ESP-IDF após verificar compatibilidade e custo. Sempre que houver FFI, documente a fronteira e as condições de segurança.

## Tempo real e telemetria

- Mantenha aquisições no caminho de maior prioridade; sinalize DATA_RDY com primitiva apropriada para ISR e leia I²C em tarefa. Use buffers duplos prealocados e transfira ownership entre aquisição e DSP. Evite alocação dinâmica no caminho crítico.
- Desacople DSP, detecção, supervisão e HTTP/WebSocket. Use filas limitadas, sincronização curta, timeouts, watchdog com progresso e recuperação de falhas. Avalie DMA quando houver benefício medido.
- Meça deadlines, jitter, latência, duração do DSP, perdas de amostras, utilização de CPU e margem de pilha com Wi-Fi ativo. Informe FLASH e RAM com evidências do build e da execução quando disponíveis.
- Preserve o [contrato WebSocket](docs/PROTOCOL.md), incluindo sequência, timestamp e estados. O dashboard apresenta séries XYZ, espectro, métricas, tempos, falhas e histórico da sessão. Configuração remota é etapa futura.

## Organização e entrega

- `firmware-esp32/` contém o firmware ativo, `dashboard/` contém a interface, `docs/` documenta hardware, arquitetura, build, contrato e experimentos. Use `tests/` e testes unitários Rust para verificações independentes de hardware quando possível.
- Use o crate `protocol/` para os tipos compartilhados pelo firmware. Mantenha o build da aplicação focado no ESP32.
- Trabalhe pelas fases de [ROADMAP.md](docs/ROADMAP.md). Documente arquivos alterados, comandos de build e gravação, testes executados, limitações e próximo passo. Peça aprovação antes de avançar de fase.
- Registre as mudanças concluídas em commits com mensagens descritivas. Inclua código, documentação e arquivos de dependências reproduzíveis. Mantenha ferramentas baixadas, credenciais e artefatos de build fora do Git.
- Não declare gravação, medições físicas ou testes de bancada sem evidências. O RT-Vibra é um protótipo acadêmico experimental.
