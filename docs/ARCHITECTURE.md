# Arquitetura de placa única

O GY-521 sinaliza DATA_RDY e fornece aceleração pelo I²C. O ESP32 concentra aquisição, DSP, detecção e servidor HTTP/WebSocket. O dashboard recebe os resultados pela rede Wi-Fi local ou pelo USB.

## Aquisição e processamento no ESP32

1. A interrupção em GPIO27 sinaliza uma tarefa FreeRTOS, que lê seis bytes e decodifica a aceleração XYZ. O relógio monotônico permite medir o intervalo e estimar perdas.
2. Dois buffers prealocados recebem janelas de 512 amostras com avanço de 128 amostras. A aquisição transfere a posse da janela ao DSP e reaproveita as 384 amostras mais recentes no próximo buffer.
3. O DSP remove a média de XYZ, calcula RMS, pico e desvio padrão, e reduz a curva a 128 pontos por eixo pela média de blocos de quatro. No eixo X, aplica Hann e FFT de 512 pontos, com 129 bins até aproximadamente 125 Hz. A janela dura 1,024 s e o espaçamento espectral nominal é 0,9765625 Hz.
4. A detecção calibra com 32 janelas sem impacto. Um impacto ou 12 janelas alteradas levam à anomalia. A recuperação exige oito janelas tranquilas. Os limiares são experimentais.

## Concorrência e supervisão

A tarefa de aquisição tem precedência sobre o DSP. Entregue ao servidor apenas o snapshot mais recente, com seção crítica curta para copiar o snapshot. Serialização JSON e envio ficam fora da seção crítica. Valide prioridades, pilhas e afinidade de tarefas com Wi-Fi ativo antes de fixar os parâmetros. A supervisão usa timeouts de aquisição e progresso das tarefas para diagnóstico e watchdog. Registre jitter e perdas, duração do processamento e idade do snapshot. O navegador mede o RTT da consulta, que representa a troca WebSocket com o ESP32.

O firmware publica os quadros locais pelo [contrato de telemetria](PROTOCOL.md). Use a [pinagem](HARDWARE.md) e consulte os resultados do [roteiro](ROADMAP.md) para reproduzir os testes de bancada.
