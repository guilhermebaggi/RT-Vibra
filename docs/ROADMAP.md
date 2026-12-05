# Migração e experimentos

A migração usa somente o ESP32 DOIT DevKit V1 e o GY-521. O código do protótipo de duas placas serve de referência para preservar os cálculos e o comportamento.

| Fase | Entrega | Critério de validação |
| --- | --- | --- |
| 1 | Revisar montagem, documentação e ambiente | Pinagem definida e porta USB identificada |
| 2 | Compilar firmware mínimo Rust + ESP-IDF e ler o MPU6050 | Boot, console, identidade `0x68`, leitura XYZ e giroscópio; validar I²C a 100 e 400 kHz |
| 3 | DATA_RDY, tarefa FreeRTOS, buffers duplos e medição de cadência | 500 Hz nominais, perdas e jitter medidos |
| 4 | Migrar DSP, calibração, detecção e supervisão | FFT e RMS conferidos com vetores conhecidos; transições e recuperação exercitadas |
| 5 | Integrar snapshots com HTTP/WebSocket e atualizar rótulos do dashboard | Navegador mostra curvas, métricas, estados e histórico com dados do sensor |
| 6 | Medir desempenho e robustez | Registrar FLASH, RAM, pilha, CPU, perdas e jitter sob carga de rede e verificar watchdog |

Na bancada, registre o estado em repouso e em uma condição periódica conhecida, usando o sensor fixo. Compare a frequência de referência com a FFT. Teste falha do sensor reiniciando com o módulo desconectado após desenergizar. Teste também a reconexão Wi-Fi e a retomada do WebSocket. Registre separadamente tempo de DSP, jitter de aquisição e RTT do navegador.

Em 5 de dezembro de 2026, o diagnóstico Rust foi compilado e gravado no ESP32 pela COM3. O MPU6050 respondeu com `WHO_AM_I=0x68` a 100 e 400 kHz e confirmou a configuração na leitura de volta.

Na fase 3, a captura da versão com GPIO27 registrou oito janelas de 512 amostras com taxas de 499,30 a 499,34 Hz, jitter máximo por janela de 8 a 85 µs e zero perdas estimadas. A métrica é calculada na tarefa ao receber a notificação, antes da leitura I²C. O teste foi curto e executado sem Wi-Fi. Os próximos experimentos incluem a FFT com uma referência conhecida e a repetição das medições com o servidor ativo. Veja [BUILD.md](BUILD.md) para reproduzir a gravação.

Na fase 4, o teste no host confirmou um tom de 31,25 Hz com amplitude de 100 mg, RMS de aproximadamente 70,7 mg e offset de 1 g. Na COM3, o firmware gravado entregou quadros com 64 pontos XYZ e 129 bins, com DSP de 6,396 a 6,417 ms nos cinco quadros conferidos e zero perdas estimadas. Foram observadas transições de normal para alerta e retorno a normal. Os limiares de detecção ainda precisam de ensaios controlados. O firmware de diagnóstico ocupa 484.144 bytes de flash.

Na fase 5, o firmware integrado foi gravado pela COM3. O console confirmou o AP e o DHCP em `192.168.71.1`, o endereço `ws://192.168.71.1/ws` e seis janelas com Wi-Fi ativo, a 499,29–499,36 Hz e zero perdas estimadas. O jitter máximo observado entre essas janelas foi 620 µs. A imagem ocupa 1.126.736 bytes de flash e 37.424 bytes de dados e BSS em DRAM estática. O teste WebSocket ponta a ponta depende de um cliente conectado ao AP.

O ajuste de visualização passou a ler somente os seis bytes de aceleração. O giroscópio permanece no módulo e o firmware mantém a referência de clock do sensor. A FFT preserva 512 pontos e avança de 256 em 256 amostras. Após a gravação, seis quadros USB mantiveram 129 bins cada, com intervalos de 512–513 ms e zero perdas estimadas. A imagem resultante ocupa 1.127.136 bytes de flash. O dashboard interpola visualmente as curvas por 180 ms e respeita a preferência de movimento reduzido.

A revisão seguinte adotou avanço de 128 amostras, 75% de sobreposição e 128 pontos XYZ no gráfico temporal. A captura USB a 230400 baud mediu intervalos de 256–257 ms, 129 bins por quadro e zero perdas estimadas. O dashboard usa transição visual de 220 ms e reduz gradualmente a escala vertical após os picos. A imagem ocupa 1.128.416 bytes de flash.

Para reduzir a contenção observada durante a calibração por Wi-Fi, a aquisição e o GPIO DATA_RDY passaram ao núcleo 1, enquanto Wi-Fi e HTTP ficam no núcleo 0. O timestamp é capturado na interrupção. Após gravar a correção, a captura serial com o AP ativo confirmou 47 quadros, intervalo máximo de 257 ms, zero perdas estimadas e transição para Normal. A imagem ocupa 1.132.000 bytes de flash. A comparação sob tráfego WebSocket precisa de um cliente conectado à rede RT-Vibra.
