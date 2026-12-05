# Hardware e montagem

A montagem usa um ESP32 DOIT DevKit V1 com módulo ESP32-WROOM-32 e um GY-521 com MPU6050. Desconecte o USB antes de ligar os jumpers. Use os rótulos dos pinos impressos na sua placa; a posição no conector pode variar entre revisões do DevKit.

| GY-521 | ESP32 DOIT DevKit V1 | Função |
| --- | --- | --- |
| VCC | 3V3 | Alimentação do sensor |
| GND | GND | Terra comum |
| SDA | GPIO21 (21 ou D21) | Dados I²C |
| SCL | GPIO22 (22 ou D22) | Clock I²C |
| AD0 | GND | Endereço I²C de 7 bits `0x68` |
| INT | GPIO27 (27 ou D27) | Interrupção DATA_RDY para aquisição periódica |
| XDA e XCL | Deixe desconectados | Barramento auxiliar do sensor |

Use a saída **3V3** do ESP32 para o GY-521. Depois de conferir a montagem, reconecte o USB do ESP32. O USB fornece alimentação, gravação e console serial. GPIO21, GPIO22 e GPIO27 podem ser usados com Wi-Fi ativo e ficam fora dos pinos de strapping e da UART0 usada pelo conversor USB. O GPIO27 pode ficar ligado já na primeira montagem; a leitura inicial por I²C funciona sem depender da interrupção.

Use fios curtos. Confirme que os pull-ups de SDA e SCL do breakout referenciam 3,3 V. Valide resposta do sensor inicialmente a 100 kHz e depois rode a aquisição a 400 kHz, conferindo erros e perdas. Com AD0 em GND, leia `WHO_AM_I` (registrador `0x75`) e espere `0x68`.

Para 500 Hz nominais, configure `DLPF_CFG=2` (94 Hz no acelerômetro, base de 1 kHz) e `SMPLRT_DIV=1`. As faixas iniciais são ±4 g (8192 LSB/g) e ±500 °/s (65,5 LSB por °/s). Leia de volta a configuração e meça a cadência de DATA_RDY.

## Orientação na bancada

O GY-521 está montado em pé, com X como eixo de interesse para a vibração. Na bancada, a leitura bruta de aproximadamente `[1001, 0, 57]` mg mostrou a gravidade projetada principalmente em X. No DSP, remova a média de cada eixo antes de calcular as métricas de vibração e use X para a FFT inicial. Mantenha a orientação durante a calibração de referência.

Referências oficiais para o módulo, o controlador e o sensor. [ESP32-WROOM-32](https://www.espressif.com/sites/default/files/documentation/esp32-wroom-32_datasheet_en.pdf) · [GPIO do ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/peripherals/gpio.html) · [Especificação MPU6050](https://invensense.tdk.com/wp-www.invensense.com/wp-content/uploads/2015/02/MPU-6000-Datasheet1.pdf) · [Mapa de registradores MPU6050](https://invensense.tdk.com/wp-content/uploads/2015/02/MPU-6000-Register-Map1.pdf)
