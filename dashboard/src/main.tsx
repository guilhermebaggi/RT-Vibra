import { StrictMode, useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { Chart as ChartJS, LinearScale, PointElement, LineElement, Tooltip, Legend } from 'chart.js'
import type { ChartData, ChartOptions } from 'chart.js'
import { Line } from 'react-chartjs-2'
import { UsbDiagnostic } from './UsbDiagnostic'
import './style.css'

ChartJS.register(LinearScale, PointElement, LineElement, Tooltip, Legend)

type Axis = [number, number, number]
const labels = {
  starting: 'Inicializando', calibrating: 'Calibrando', normal: 'Normal',
  alert: 'Alerta', anomaly: 'Anomalia', sensor_fault: 'Falha do sensor',
} as const
type SensorState = keyof typeof labels
type Live = {
  link: 'live'; age_ms: number; lost_frames: number; sequence: number; timestamp_ms: number
  state: SensorState; rms_mg: Axis; peak_mg: Axis; deviation_mg: Axis
  dominant_mhz: number; spectral_peak_mg: number; band_rms_mg: Axis; impacts: number
  missed: number; jitter_us: number; processing_us: number; sample_hz: number; window: number
  wave: Axis[]; spectrum: number[]
}
type Packet = Live | { link: 'waiting' | 'stale'; age_ms?: number; lost_frames: number }
type Event = { time: string; state: SensorState; sequence: number; impacts: number }
type SocketState = 'connecting' | 'online' | 'offline'

const axes = ['X', 'Y', 'Z']
const axisColors = ['#54e2c1', '#8baaff', '#f2b465']
const number = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 2 })
const axis = (value: unknown): value is Axis =>
  Array.isArray(value) && value.length === 3 && value.every(Number.isFinite)

function decode(data: unknown): Packet | null {
  if (typeof data !== 'string' || data.length > 20_000) return null
  try {
    const p = JSON.parse(data)
    if (!p || !Number.isFinite(p.lost_frames)) return null
    if (p.link === 'waiting' || p.link === 'stale') return p
    const scalars = ['age_ms', 'sequence', 'timestamp_ms', 'dominant_mhz', 'spectral_peak_mg',
      'impacts', 'missed', 'jitter_us', 'processing_us', 'sample_hz', 'window']
    if (p.link !== 'live' || !Object.hasOwn(labels, p.state) ||
      !scalars.every((key) => Number.isFinite(p[key])) || p.sample_hz <= 0 || p.window <= 0 ||
      ![p.rms_mg, p.peak_mg, p.deviation_mg, p.band_rms_mg].every(axis) ||
      !Array.isArray(p.wave) || ![64, 128].includes(p.wave.length) || !p.wave.every(axis) ||
      !Array.isArray(p.spectrum) || p.spectrum.length !== 129 || !p.spectrum.every(Number.isFinite)) return null
    return p
  } catch {
    return null
  }
}

function useTelemetry(address: string) {
  const [connection, setConnection] = useState<SocketState>('connecting')
  const [packet, setPacket] = useState<Packet | null>(null)
  const [rtt, setRtt] = useState<number | null>(null)
  const [events, setEvents] = useState<Event[]>([])
  useEffect(() => {
    let ws: WebSocket
    let retry = 0
    let poll = 0
    let disposed = false
    let requestedAt: number | null = null
    let lastSequence: number | null = null
    let lastFault: SensorState | null = null
    setEvents([])
    setPacket(null)
    setRtt(null)
    const stopPoll = () => window.clearInterval(poll)

    function connect() {
      setConnection('connecting')
      ws = new WebSocket(address)
      function request() {
        if (ws.readyState !== WebSocket.OPEN) return
        if (requestedAt !== null) {
          if (performance.now() - requestedAt > 3000) ws.close()
          return
        }
        requestedAt = performance.now()
        ws.send('get')
      }
      ws.onopen = () => {
        if (disposed) return
        setConnection('online')
        request()
        poll = window.setInterval(request, 150)
      }
      ws.onmessage = ({ data }) => {
        const result = decode(data)
        if (disposed || result === null) return
        if (requestedAt !== null) setRtt(performance.now() - requestedAt)
        requestedAt = null
        setPacket(result)
        if (result.link !== 'live') {
          lastFault = null
          return
        }
        if (result.sequence === lastSequence) return
        lastSequence = result.sequence
        if (result.state === 'alert' || result.state === 'anomaly' || result.state === 'sensor_fault') {
          if (lastFault !== result.state || result.impacts > 0) {
            setEvents((old) => [{
              time: new Date().toLocaleTimeString('pt-BR'), state: result.state,
              sequence: result.sequence, impacts: result.impacts,
            }, ...old].slice(0, 40))
          }
          lastFault = result.state
        } else {
          lastFault = null
        }
      }
      ws.onerror = () => ws.close()
      ws.onclose = () => {
        stopPoll()
        requestedAt = null
        if (disposed) return
        setConnection('offline')
        setPacket(null)
        setRtt(null)
        retry = window.setTimeout(connect, 1500)
      }
    }
    connect()
    return () => {
      disposed = true
      window.clearTimeout(retry)
      stopPoll()
      ws?.close()
    }
  }, [address])
  return { connection, packet, rtt, events }
}

function useDisplayLimit(peak: number, sequence: number | undefined) {
  const [limit, setLimit] = useState(0.02)
  useEffect(() => {
    if (sequence === undefined) {
      setLimit(0.02)
      return
    }
    setLimit((previous) => {
      const required = Math.max(0.02, peak * 1.15)
      return required > previous ? required : Math.max(required, previous * 0.96)
    })
  }, [peak, sequence])
  return Math.max(limit, peak * 1.15)
}

const chartOptions = (xUnit: string, maximum: number, minimum: number, top: number): ChartOptions<'line'> => ({
  animation: window.matchMedia('(prefers-reduced-motion: reduce)').matches
    ? false : { duration: 220, easing: 'linear' },
  responsive: true, maintainAspectRatio: false, parsing: false,
  interaction: { mode: 'nearest', intersect: false },
  plugins: { legend: { labels: { color: '#b4c5d2', usePointStyle: true, boxWidth: 8 } } },
  scales: {
    x: { type: 'linear', min: 0, max: maximum, title: { display: true, text: xUnit, color: '#a3b6c3' },
      ticks: { color: '#a3b6c3', maxTicksLimit: 7 }, grid: { color: '#263747' } },
    y: { type: 'linear', min: minimum, max: top, title: { display: true, text: 'g', color: '#a3b6c3' },
      ticks: { color: '#a3b6c3', maxTicksLimit: 6 }, grid: { color: '#263747' } },
  },
})

function Metric({ label, value, unit }: { label: string; value?: number; unit: string }) {
  return <div className="metric"><span>{label}</span><strong>{value === undefined ? '—' : number.format(value)}</strong><small>{unit}</small></div>
}

function App() {
  const [address, setAddress] = useState('ws://192.168.71.1/ws')
  const [input, setInput] = useState(address)
  const [addressError, setAddressError] = useState('')
  const { connection, packet: networkPacket, rtt, events: networkEvents } = useTelemetry(address)
  const [usbConnected, setUsbConnected] = useState(false)
  const [usbPacket, setUsbPacket] = useState<Packet | null>(null)
  const [usbEvents, setUsbEvents] = useState<Event[]>([])
  const usbFault = useRef<SensorState | null>(null)
  const packet = usbConnected ? usbPacket : networkPacket
  const events = usbConnected ? usbEvents : networkEvents
  const live = packet?.link === 'live' ? packet : null
  const frame = live && live.state !== 'starting' && live.state !== 'sensor_fault' ? live : null
  const waveLimit = useDisplayLimit(frame ? Math.max(...frame.wave.flat().map(Math.abs)) / 1000 : 0, frame?.sequence)
  const spectrumLimit = useDisplayLimit(frame ? Math.max(...frame.spectrum) / 1000 : 0, frame?.sequence)
  const waveOptions = useMemo(() => chartOptions('Tempo na janela (ms)', 1040, -waveLimit, waveLimit), [waveLimit])
  const spectrumOptions = useMemo(() => chartOptions('Frequência (Hz)', 128, 0, spectrumLimit), [spectrumLimit])
  const linkLabel = usbConnected ? (live ? 'Telemetria ativa por USB' : 'USB conectado · aguardando janela')
    : connection === 'connecting' ? 'Conectando por Wi-Fi' : connection === 'offline' ? 'ESP32 desconectado'
    : packet?.link === 'stale' ? 'Telemetria expirada' : packet?.link === 'live' ? 'Telemetria ativa' : 'Aguardando telemetria'

  function acceptUsbFrame(line: string | null) {
    const frame = decode(line)
    setUsbPacket(frame)
    if (frame?.link !== 'live' || !['alert', 'anomaly', 'sensor_fault'].includes(frame.state)) {
      usbFault.current = null
      return
    }
    if (usbFault.current !== frame.state || frame.impacts > 0) {
      setUsbEvents((old) => [{
        time: new Date().toLocaleTimeString('pt-BR'), state: frame.state,
        sequence: frame.sequence, impacts: frame.impacts,
      }, ...old].slice(0, 40))
    }
    usbFault.current = frame.state
  }

  const wave = useMemo<ChartData<'line'>>(() => ({
    datasets: axes.map((label, i) => ({
      label, data: frame?.wave.map((sample, j) => ({
        x: j * frame.window / frame.wave.length / frame.sample_hz * 1000, y: sample[i] / 1000,
      })) ?? [], pointRadius: 0, borderWidth: 1.6, borderColor: axisColors[i], backgroundColor: axisColors[i],
    })),
  }), [frame])
  const spectrum = useMemo<ChartData<'line'>>(() => ({
    datasets: [{ label: 'Eixo X', data: frame?.spectrum.map((v, i) => ({
      x: i * frame.sample_hz / frame.window, y: v / 1000,
    })) ?? [], pointRadius: 0, borderWidth: 1.6, borderColor: axisColors[0], backgroundColor: axisColors[0] }],
  }), [frame])

  return <main className="mx-auto w-full max-w-[1440px] px-4 py-8 md:px-8">
    <header className="masthead">
      <div className="brand">
        <div className="mark" aria-hidden="true">
          <svg viewBox="0 0 40 40"><path d="M3 21h6l4-10 6 20 5-16 3 6h10" /></svg>
        </div>
        <div><h1>RT-Vibra</h1><p>Monitor de vibração mecânica</p></div>
      </div>
      <span className="status" data-active={live !== null}><i />{linkLabel}</span>
    </header>

    <UsbDiagnostic onConnection={(connected) => {
      setUsbConnected(connected)
      if (connected) setUsbEvents([])
    }} onFrame={acceptUsbFrame} />
    <section className="connection surface" aria-label="Conexão">
      <form onSubmit={(event) => {
        event.preventDefault()
        try {
          const url = new URL(input.trim())
          if ((url.protocol !== 'ws:' && url.protocol !== 'wss:') || url.username || url.password) throw new Error()
          setAddress(url.href)
          setAddressError('')
        } catch { setAddressError('Informe um endereço ws:// ou wss:// válido.') }
      }}>
        <label htmlFor="endpoint">Endereço do ESP32</label>
        <div className="endpoint"><input id="endpoint" value={input} onChange={(e) => setInput(e.target.value)} spellCheck={false} /><button type="submit">Conectar</button></div>
        {addressError && <p className="error" role="alert">{addressError}</p>}
      </form>
      <div className="condition"><span>Estado do sistema</span><strong data-state={live?.state}>{live ? labels[live.state] : '—'}</strong></div>
      <div className="condition"><span>Último quadro</span><strong>{usbConnected
        ? (live ? `#${number.format(live.sequence)} · USB` : '—')
        : packet?.age_ms === undefined ? '—' : `${number.format(packet.age_ms)} ms atrás`}</strong></div>
    </section>

    <section className="metrics" aria-label="Indicadores da aquisição">
      <Metric label="Frequência dominante X" value={frame ? frame.dominant_mhz / 1000 : undefined} unit="Hz" />
      <Metric label="RMS de vibração X" value={frame ? frame.rms_mg[0] / 1000 : undefined} unit="g" />
      <Metric label="Pico de aceleração X" value={frame ? frame.peak_mg[0] / 1000 : undefined} unit="g" />
      <Metric label="Amostras perdidas" value={live?.missed} unit="desde o início" />
    </section>

    <div className="plots">
      <section className="surface plot"><h2>Aceleração no tempo</h2><p>Componente de vibração nos três eixos</p>
        <div className="chart"><Line aria-label="Gráfico de aceleração no tempo" data={wave} options={waveOptions} />
          {!frame && <span className="empty-chart">Aguardando uma janela válida</span>}</div>
      </section>
      <section className="surface plot"><h2>Espectro de frequência</h2><p>FFT de 512 pontos · eixo X</p>
        <div className="chart"><Line aria-label="Gráfico do espectro de frequência" data={spectrum} options={spectrumOptions} />
          {!frame && <span className="empty-chart">Aguardando uma janela válida</span>}</div>
      </section>
    </div>

    <div className="details">
      <section className="surface detail"><h2>Métricas por eixo</h2>
        <table><thead><tr><th>Eixo</th><th>RMS (g)</th><th>Pico (g)</th><th>Desvio (g)</th></tr></thead>
          <tbody>{axes.map((name, i) => <tr key={name}><th scope="row" style={{ color: axisColors[i] }}>{name}</th>
            {[frame?.rms_mg[i], frame?.peak_mg[i], frame?.deviation_mg[i]].map((value, index) =>
              <td key={index}>{value === undefined ? '—' : number.format(value / 1000)}</td>)}
          </tr>)}</tbody></table>
        <h3>RMS por faixa no eixo X</h3>
        <dl>{['Até 20 Hz', '20–60 Hz', '60–125 Hz'].map((name, i) =>
          <div key={name}><dt>{name}</dt><dd>{frame ? `${number.format(frame.band_rms_mg[i] / 1000)} g` : '—'}</dd></div>)}</dl>
      </section>
      <section className="surface detail"><h2>Tempos e comunicação</h2>
        <dl>{[
          ['Jitter máximo na janela', frame ? `${number.format(frame.jitter_us)} µs` : '—'],
          ['Tempo de processamento', frame ? `${number.format(frame.processing_us / 1000)} ms` : '—'],
          ['Ida e volta por Wi-Fi', usbConnected || rtt === null ? '—' : `${number.format(rtt)} ms`],
          ['Sequência', live ? number.format(live.sequence) : '—'],
          ['Impactos na janela', frame ? number.format(frame.impacts) : '—'],
        ].map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
      </section>
      <section className="surface detail"><h2>Histórico de irregularidades</h2>
        {events.length === 0 ? <p className="blank">Nenhuma irregularidade registrada nesta sessão.</p> :
          <ul className="events">{events.map((event, i) => <li key={`${event.sequence}-${i}`}>
            <span><strong>{labels[event.state]}</strong><small>Quadro {event.sequence}{event.impacts ? ` · impactos: ${event.impacts}` : ''}</small></span><time>{event.time}</time>
          </li>)}</ul>}
      </section>
    </div>
  </main>
}

createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>)
