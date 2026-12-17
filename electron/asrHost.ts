/**
 * Main-process host for the ASR engine, running in an Electron
 * utilityProcess (separate OS process): spawn, forward audio, relay events,
 * clean shutdown.
 *
 * Why a process and not worker_threads: DML inference inside the Electron
 * main process hangs on real segments once Chromium GPU work is active
 * (root-caused 2026-07-09; the Natively "0 segments" bug). A separate node
 * process matches the environment the engine was validated in.
 */
import { utilityProcess } from 'electron';
import { join } from 'path';
import type { WorkerInMessage, WorkerOutMessage, WorkerPcm } from './asr/contract';
import type { AsrEvent, Speaker } from '../shared/protocol';
import { DEFAULT_VAD_OPTIONS, rms } from './asr/vad';

const CLOUD_IDLE_MS = 30_000;
// 100 ms frames, two inputs. Never keep an unbounded audio queue during startup.
const MAX_STARTUP_FRAMES = 60;

function newActivity() {
  return { active: false, frames: 0, signalFrames: 0, forwarded: 0, partials: 0, finals: 0 };
}
export type ChannelActivity = ReturnType<typeof newActivity>;

export interface AsrHostOptions {
  backend: 'local' | 'cloud' | 'cloud-realtime';
  modelsDir: string;
  modelId: string;
  ep: ('dml' | 'cpu')[];
  language: 'auto' | string;
  cloud?: { baseUrl: string; model: string; apiKey: string };
}

export class AsrHost {
  private child: Electron.UtilityProcess | null = null;
  private loadCloudOptions?: () => AsrHostOptions;
  private idleTimer?: NodeJS.Timeout;
  private pending: WorkerPcm[] = [];
  readonly activity = { them: newActivity(), me: newActivity() };
  private listeners = new Set<(ev: AsrEvent) => void>();
  /** replayed to late-attaching windows */
  lastReady: AsrEvent | null = null;
  lastStatus: AsrEvent | null = null;

  onEvent(cb: (ev: AsrEvent) => void): () => void {
    this.listeners.add(cb);
    return () => this.listeners.delete(cb);
  }

  private emit(ev: AsrEvent): void {
    if (ev.kind === 'ready') this.lastReady = ev;
    if (ev.kind === 'partial') this.activity[ev.speaker].partials++;
    if (ev.kind === 'segment') this.activity[ev.speaker].finals++;
    if (ev.kind === 'status') this.lastStatus = ev;
    for (const cb of this.listeners) cb(ev);
  }

  get capturing(): boolean {
    return this.activity.them.active || this.activity.me.active;
  }

  // The renderer can start capture in standby. Resolve credentials only on wake.
  prepareCloud(load: () => AsrHostOptions): void {
    this.loadCloudOptions = load;
    if (this.capturing) this.start(load());
    else this.emit({ kind: 'status', state: 'standby', queuedSegments: 0 });
  }

  beginCapture(channel: Speaker): void {
    clearTimeout(this.idleTimer);
    if (!this.activity[channel].active) this.activity[channel] = { ...newActivity(), active: true };
    if (!this.child && this.loadCloudOptions) this.start(this.loadCloudOptions());
  }

  endCapture(channel: Speaker): void {
    if (!this.activity[channel].active) return;
    this.activity[channel].active = false;
    this.pending = this.pending.filter((frame) => frame.channel !== channel);
    this.send({ type: 'flush', channel });
    if (this.loadCloudOptions && !this.capturing) this.scheduleIdleRelease();
  }

  private scheduleIdleRelease(): void {
    clearTimeout(this.idleTimer);
    this.idleTimer = setTimeout(() => {
      if (this.capturing || !this.child || !this.loadCloudOptions) return;
      // A segment-based provider may still be completing the final utterance.
      if (this.lastStatus?.kind === 'status' && this.lastStatus.state === 'transcribing') {
        this.scheduleIdleRelease();
        return;
      }
      void this.releaseChild();
      this.emit({ kind: 'status', state: 'standby', queuedSegments: 0 });
    }, CLOUD_IDLE_MS);
  }

  start(opts: AsrHostOptions): void {
    if (this.child) return;
    this.emit({ kind: 'status', state: 'loading', queuedSegments: 0 });
    const child = utilityProcess.fork(join(__dirname, 'asrWorker.js'), [], {
      serviceName: 'MeetingCopilot ASR',
      // 'inherit' binds to the console, NOT redirected stdout — pipe and
      // forward manually so worker logs land in the main process log.
      stdio: 'pipe',
    });
    this.child = child;
    child.stdout?.on('data', (d: Buffer) => process.stdout.write(d));
    child.stderr?.on('data', (d: Buffer) => process.stderr.write(d));

    child.on('message', (msg: WorkerOutMessage) => {
      if (child !== this.child) return;
      switch (msg.type) {
        case 'ready':
          this.emit({ kind: 'ready', loadMs: msg.loadMs, warmMs: msg.warmMs, ep: msg.ep, gpuSuspect: msg.gpuSuspect });
          for (const frame of this.pending) this.forward(frame);
          this.pending = [];
          break;
        case 'segment':
          this.emit({
            kind: 'segment',
            id: msg.id,
            text: msg.text,
            lang: msg.lang,
            speaker: msg.speaker,
            audioMs: msg.audioMs,
            timings: {
              speechStartTs: msg.speechStartTs,
              speechEndTs: msg.speechEndTs,
              vadCloseTs: msg.vadCloseTs,
              inferStartTs: msg.inferStartTs,
              inferEndTs: msg.inferEndTs,
            },
          });
          break;
        case 'partial':
          this.emit({ kind: 'partial', speaker: msg.speaker, text: msg.text });
          break;
        case 'status':
          this.emit({ kind: 'status', state: msg.state, queuedSegments: msg.queuedSegments });
          break;
        case 'error':
          if (msg.fatal) this.pending = [];
          this.emit({ kind: 'error', message: msg.message, fatal: msg.fatal });
          break;
      }
    });
    child.on('exit', (code) => {
      // An old process can exit after a replacement has already started.
      if (child !== this.child) return;
      this.child = null;
      this.pending = [];
      this.lastReady = null;
      this.emit({ kind: 'error', message: `asr process exited with code ${code}`, fatal: true });
    });

    this.send({
      type: 'init',
      backend: opts.backend,
      modelsDir: opts.modelsDir,
      modelId: opts.modelId,
      ep: opts.ep,
      language: opts.language,
      cloud: opts.cloud,
    });
  }

  private send(msg: WorkerInMessage): void {
    this.child?.postMessage(msg);
  }

  sendPcm(buf: ArrayBuffer, captureTs: number, channel: Speaker): void {
    const activity = this.activity[channel];
    if (!activity.active) return;
    const pcm = new Float32Array(buf);
    activity.frames++;
    if (rms(pcm) > DEFAULT_VAD_OPTIONS.absSilenceRms) activity.signalFrames++;
    if (!this.child) return;
    const frame: WorkerPcm = { type: 'pcm', pcm, captureTs, channel };
    if (this.loadCloudOptions && !this.lastReady) {
      if (this.pending.length >= MAX_STARTUP_FRAMES) this.pending.shift();
      this.pending.push(frame);
      return;
    }
    this.forward(frame);
  }

  private forward(frame: WorkerPcm): void {
    this.send(frame);
    this.activity[frame.channel].forwarded++;
  }

  setLanguage(language: 'auto' | string): void {
    this.send({ type: 'config', language });
  }

  async stop(): Promise<void> {
    clearTimeout(this.idleTimer);
    this.loadCloudOptions = undefined;
    await this.releaseChild();
  }

  private async releaseChild(): Promise<void> {
    this.pending = [];
    this.lastReady = null;
    this.lastStatus = null;
    const child = this.child;
    if (!child) return;
    this.child = null;
    await new Promise<void>((resolve) => {
      const timeout = setTimeout(() => { child.kill(); resolve(); }, 1500);
      child.once('exit', () => { clearTimeout(timeout); resolve(); });
      child.postMessage({ type: 'shutdown' } satisfies WorkerInMessage);
    });
  }
}
