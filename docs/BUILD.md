# Compilar e gravar no Windows

O alvo é `xtensa-esp32-espidf`, com ESP-IDF v5.4.4 e `esp-idf-svc` 0.54.2 fixados no [Cargo.toml](../firmware-esp32/Cargo.toml). O firmware lê o MPU6050 diretamente e publica por USB e pela rede Wi-Fi do ESP32. [Rust on ESP Book](https://docs.espressif.com/projects/rust/book/) · [Template esp-idf](https://github.com/esp-rs/esp-idf-template)

## Verificar o ambiente

Na raiz do projeto, em um Developer PowerShell do Visual Studio com a toolchain MSVC de host disponível, carregue o ambiente local existente:

```powershell
$rt = (Resolve-Path .rt-env).Path
$env:RUSTUP_HOME = Join-Path $rt 'rustup'
$env:CARGO_HOME = Join-Path $rt 'cargo'
$env:Path = "$env:CARGO_HOME\bin;$rt\python\cpython-3.12.16-windows-x86_64-none;$rt\espflash;$env:Path"
$env:LIBCLANG_PATH = Join-Path $env:RUSTUP_HOME 'toolchains\esp\xtensa-esp32-elf-clang\esp-clang\bin'
Get-Command cargo,ldproxy,link.exe,espflash -ErrorAction SilentlyContinue
rustup toolchain list
[System.IO.Ports.SerialPort]::GetPortNames()
```

O ambiente local contém `cargo`, `ldproxy` e `espflash` 4.7.0. O Visual Studio Build Tools 2022 17.14.45 fornece MSVC x64 e o SDK do Windows 11 26100. Use o Python base porque o ESP-IDF gerencia seu próprio ambiente virtual. O `espflash board-info` confirmou um ESP32 revisão 3.1 com 4 MB de flash na COM3 via conversor CH9102.

## Compilar e gravar

### Diagnóstico I²C e aquisição periódica

No diretório `firmware-esp32/`, compile e grave o alvo de diagnóstico:

```powershell
$env:CARGO_WORKSPACE_DIR = (Get-Location).Path
$env:CARGO_TARGET_DIR = 'C:\rtvb\t'
$env:ESP_IDF_TOOLS_INSTALL_DIR = 'custom:C:\rtvb\idf'
cargo +esp build --release --locked --bin mpu-diagnostic
espflash list-ports --list-all-ports
espflash flash --port COMx --monitor --monitor-baud 230400 "$env:CARGO_TARGET_DIR\xtensa-esp32-espidf\release\mpu-diagnostic"
```

O caminho curto evita o limite de diretório de saída do `esp-idf-sys` no Windows. `CARGO_WORKSPACE_DIR` aponta para `firmware-esp32/` para que o build encontre a versão do ESP-IDF fixada no manifesto, mesmo com a saída em outro diretório.

Substitua `COMx` pela porta confirmada do ESP32. No console, espere `WHO_AM_I=0x68` a 100 e 400 kHz, a confirmação da configuração e um relatório por janela de 512 amostras. O relatório inclui taxa, jitter, estimativa acumulada de perdas e a última leitura XYZ em mg. O firmware usa DATA_RDY no GPIO27.

Os dois testes de decodificação e escala passaram no host. O build de diagnóstico compilou com ESP-IDF v5.4.4 e foi gravado na COM3. A imagem de aplicação ocupou 402.352 bytes de flash. As seções estáticas de dados e BSS em DRAM somaram 13.800 bytes, e os segmentos carregados em IRAM somaram 52.040 bytes. Esses números não representam o pico de pilha e heap em execução.

Com a aquisição por interrupção, a imagem ocupa 453.632 bytes de flash, e a DRAM estática de dados e BSS soma 15.376 bytes. As duas janelas são alocadas durante a inicialização, com 12.288 bytes de amostras ao todo. A medição do pico de heap e pilha permanece pendente.

### Firmware integrado

Depois de validar as ferramentas, execute a partir da raiz:

```powershell
Set-Location firmware-esp32
$env:CARGO_WORKSPACE_DIR = (Get-Location).Path
$env:CARGO_TARGET_DIR = 'C:\rtvb\t'
$env:ESP_IDF_TOOLS_INSTALL_DIR = 'custom:C:\rtvb\idf'
cargo +esp build --release --locked
espflash list-ports --list-all-ports
espflash flash --port COMx --monitor --monitor-baud 230400 "$env:CARGO_TARGET_DIR\xtensa-esp32-espidf\release\rt-vibra-esp32"
```

Substitua `COMx` pela porta confirmada. Na primeira gravação do port, confira a identificação do MPU6050, o estado inicial do firmware e depois a URL WebSocket quando o servidor estiver integrado. Registre o tamanho do binário e o uso de memória no build e acompanhe heap e margem de pilha em execução.

## Dashboard

Em outro terminal, a partir da raiz:

```powershell
Set-Location dashboard
npm.cmd ci
npm.cmd run build
npm.cmd run dev
```

Abra `http://127.0.0.1:5173`. Com o servidor integrado, conecte o computador ao AP **RT-Vibra** (senha de bancada atual `rtvibra-lab`) e informe a URL `ws://<IP-do-ESP32>/ws` exibida no console.
