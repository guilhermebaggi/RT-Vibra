# RT-Vibra

Analisador acadêmico de vibração mecânica com um ESP32 DOIT DevKit V1, um GY-521/MPU6050 e um dashboard web. O ESP32 lê a aceleração em três eixos, processa as janelas, detecta irregularidades e publica telemetria por USB e Wi-Fi.

`GY-521 → I²C + DATA_RDY → ESP32 → Wi-Fi / WebSocket → dashboard`

## Montagem e execução

Monte o sensor seguindo a [pinagem](docs/HARDWARE.md), com o USB desconectado. A bancada validou a COM3 como porta do ESP32.

O firmware integrado adquire amostras por DATA_RDY, calcula RMS e FFT no eixo X e publica os mesmos gráficos e métricas por USB e WebSocket. Para USB, use **Ler ESP32 por USB** no Chrome ou Edge. Para WebSocket, conecte o computador à rede Wi-Fi **RT-Vibra**. Consulte [os comandos de gravação](docs/BUILD.md) e o [roteiro](docs/ROADMAP.md).

- [Arquitetura e processamento](docs/ARCHITECTURE.md)
- [Compilação e gravação](docs/BUILD.md)
- [Contrato HTTP e WebSocket](docs/PROTOCOL.md)

## Organização

- `firmware-esp32/` contém aquisição, DSP e servidor.
- `protocol/` contém os tipos e constantes da telemetria usados pelo firmware.
- `dashboard/` contém a interface React.
- `docs/` contém montagem, compilação e resultados de bancada.
