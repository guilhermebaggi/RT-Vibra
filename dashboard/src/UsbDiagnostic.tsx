import { useRef, useState } from 'react'

type SerialPort = {
  open(options: { baudRate: number }): Promise<void>
  close(): Promise<void>
  readable: ReadableStream<Uint8Array> | null
}

type Reading = {
  rate: number
  jitter: number
  missed: number
  accel: string
}

const report = /^window=512 rate_hz=([\d.]+) jitter_us=(\d+) missed_est=(\d+) accel_mg=\[([^\]]+)\](?: gyro_mdps=\[[^\]]+\])?$/

export function UsbDiagnostic({ onFrame, onConnection }: {
  onFrame: (line: string | null) => void
  onConnection: (connected: boolean) => void
}) {
  const readerRef = useRef<ReadableStreamDefaultReader<Uint8Array> | null>(null)
  const [active, setActive] = useState(false)
  const [reading, setReading] = useState<Reading | null>(null)
  const [status, setStatus] = useState('')

  async function connect() {
    const serial = (navigator as Navigator & { serial?: { requestPort(): Promise<SerialPort> } }).serial
    if (!serial) {
      setStatus('Abra este endereço local no Chrome ou Edge para usar a porta USB.')
      return
    }
    setActive(true)
    setReading(null)
    let port: SerialPort | undefined
    let opened = false
    try {
      port = await serial.requestPort()
      await port.open({ baudRate: 230400 })
      opened = true
      onConnection(true)
      const reader = port.readable?.getReader()
      if (!reader) throw new Error('A porta não forneceu um fluxo de leitura.')
      readerRef.current = reader
      setStatus('Aguardando a próxima janela de 512 amostras…')
      const decoder = new TextDecoder()
      let pending = ''
      try {
        while (true) {
          const { value, done } = await reader.read()
          if (done) break
          const lines = (pending + decoder.decode(value, { stream: true })).split('\n')
          pending = (lines.pop() ?? '').slice(-20_000)
          for (const line of lines) {
            const text = line.trim()
            if (text.startsWith('{')) {
              onFrame(text)
              continue
            }
            const match = report.exec(text)
            if (match) {
              const [, rate, jitter, missed, accel] = match
              setReading({ rate: Number(rate), jitter: Number(jitter), missed: Number(missed), accel })
              setStatus('Dados reais do MPU6050 recebidos pelo USB.')
            } else if (line.includes('DATA_RDY timeout')) {
              onFrame(null)
              setReading(null)
              setStatus('O ESP32 está aguardando o sinal DATA_RDY no GPIO27.')
            }
          }
        }
        setStatus('Leitura USB encerrada.')
      } finally {
        reader.releaseLock()
        readerRef.current = null
      }
    } catch (error) {
      setStatus(error instanceof DOMException && error.name === 'NotFoundError'
        ? 'Nenhuma porta USB selecionada.'
        : 'Falha ao ler a porta. Feche outros monitores seriais e confira se o ESP32 está conectado.')
    } finally {
      if (opened) await port?.close().catch(() => {})
      onFrame(null)
      onConnection(false)
      setActive(false)
    }
  }

  return <section className="surface detail" aria-label="Teste do MPU6050 por USB">
    <h2>Teste ao vivo por USB</h2>
    <p>Selecione a porta do ESP32 para acompanhar a aquisição sem Wi-Fi.</p>
    {active
      ? <button onClick={() => void readerRef.current?.cancel()}>Encerrar leitura USB</button>
      : <button onClick={() => void connect()}>Ler ESP32 por USB</button>}
    <p role="status">{status}</p>
    {reading && <dl>
      <div><dt>Taxa de aquisição</dt><dd>{reading.rate.toLocaleString('pt-BR')} Hz</dd></div>
      <div><dt>Jitter máximo da janela</dt><dd>{reading.jitter} µs</dd></div>
      <div><dt>Amostras perdidas estimadas</dt><dd>{reading.missed}</dd></div>
      <div><dt>Última aceleração XYZ</dt><dd>[{reading.accel}] mg</dd></div>
    </dl>}
  </section>
}
