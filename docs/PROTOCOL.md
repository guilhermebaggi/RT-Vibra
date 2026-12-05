# Telemetria HTTP e WebSocket

O firmware integrado e o diagnóstico transmitem por USB um objeto JSON por linha a 230400 baud com os mesmos campos do snapshot. O dashboard aceita essa fonte ao selecionar **Ler ESP32 por USB**. A taxa nominal do sensor é 500 Hz. O campo `sample_hz` informa a taxa medida na janela, usada para posicionar pontos nos gráficos.

O servidor do ESP32 responde ao texto `get` enviado a `/ws` com o último snapshot JSON. `GET /health` fornece o mesmo estado. O dashboard consulta a cada 150 ms e mede a ida e volta. A aquisição e o DSP publicam um novo snapshot a cada 128 amostras, com janelas de 512 amostras e 75% de sobreposição.

| Campo | Significado |
| --- | --- |
| `link` | `waiting` antes do primeiro snapshot, `live` enquanto estiver atualizado, `stale` após 3500 ms sem publicação |
| `age_ms` | Idade da última publicação no ESP32, em ms |
| `sequence`, `timestamp_ms` | Sequência da publicação com retorno após overflow e tempo monotônico de início da janela em ms desde o boot |
| `state` | `starting`, `calibrating`, `normal`, `alert`, `anomaly` ou `sensor_fault` |
| `rms_mg`, `peak_mg`, `deviation_mg` | Vetores XYZ em mg |
| `dominant_mhz`, `spectral_peak_mg` | Frequência dominante em mHz e pico espectral X em mg |
| `band_rms_mg` | RMS das três bandas de X em mg |
| `wave`, `spectrum` | 128 triplas XYZ em mg (64 nas versões anteriores) e 129 amplitudes X em mg |
| `sample_hz`, `window` | Taxa nominal em Hz e amostras por janela |
| `impacts`, `missed`, `jitter_us`, `processing_us` | Impactos na janela, perdas acumuladas de amostras, jitter máximo na janela e duração do DSP |
| `lost_frames` | Campo numérico de compatibilidade com o dashboard atual. Durante o port, manter em zero até atualizar o esquema e a interface em conjunto |

O firmware deve publicar diagnóstico durante inicialização e falha do sensor, permitindo distinguir sensor indisponível de snapshot expirado ou conexão WebSocket interrompida. O dashboard oculta curvas em inicialização, falha do sensor e expiração. Sequência, idade do quadro, tempo de DSP e RTT medem grandezas diferentes. A latência física ponta a ponta exige instrumentação adicional.
