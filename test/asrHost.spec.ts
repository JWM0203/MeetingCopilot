import { EventEmitter } from 'node:events';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkerInMessage } from '../electron/asr/contract';
import { AsrHost, type AsrHostOptions } from '../electron/asrHost';

const fork = vi.hoisted(() => vi.fn());
vi.mock('electron', () => ({ utilityProcess: { fork } }));

class FakeChild extends EventEmitter {
  messages: WorkerInMessage[] = [];
  postMessage(msg: WorkerInMessage) { this.messages.push(msg); }
  kill = vi.fn();
  ready() {
    this.emit('message', { type: 'ready', ep: 'cloud-rt', loadMs: 0, warmMs: 0, gpuSuspect: false });
  }
}

const cloud = (): AsrHostOptions => ({
  backend: 'cloud-realtime', language: 'auto', modelsDir: '', modelId: '', ep: ['cpu'],
  cloud: { baseUrl: 'wss://example.invalid', model: 'fixture', apiKey: 'fixture' },
});
const pcm = (amp = 0.2) => new Float32Array(1600).fill(amp).buffer;

describe('ASR capture lifecycle', () => {
  let host: AsrHost;
  let child: FakeChild;
  beforeEach(() => {
    vi.useFakeTimers();
    fork.mockReset().mockImplementation(() => child = new FakeChild());
    host = new AsrHost();
  });
  afterEach(() => { vi.clearAllTimers(); vi.useRealTimers(); });

  it('defers cloud startup, buffers cold frames and discards only stopped input', () => {
    host.prepareCloud(cloud);
    expect(host.lastStatus).toMatchObject({ state: 'standby' });
    expect(host.lastReady).toBeNull();
    expect(fork).not.toHaveBeenCalled();
    host.beginCapture('me');
    host.beginCapture('them');
    host.sendPcm(pcm(), 1, 'me');
    host.sendPcm(pcm(0), 2, 'them');
    host.endCapture('me');
    host.sendPcm(pcm(), 3, 'me');
    expect(fork).toHaveBeenCalledTimes(1);
    expect(child.messages.map(m => m.type)).toEqual(['init', 'flush']);
    child.ready();
    expect(child.messages.at(-1)).toMatchObject({ type: 'pcm', channel: 'them', captureTs: 2 });
    expect(host.activity.me).toMatchObject({ active: false, frames: 1, signalFrames: 1, forwarded: 0 });
    expect(host.activity.them).toMatchObject({ active: true, frames: 1, signalFrames: 0, forwarded: 1 });
  });

  it.each(['them', 'me'] as const)('flushes only %s, keeps the peer alive and cancels idle release on restart', channel => {
    const other = channel === 'me' ? 'them' : 'me';
    host.prepareCloud(cloud);
    host.beginCapture(channel);
    host.beginCapture(other);
    child.ready();
    host.endCapture(channel);
    host.endCapture(channel);
    vi.advanceTimersByTime(60_000);
    expect(child.messages.slice(1)).toEqual([{ type: 'flush', channel }]);
    host.endCapture(other);
    vi.advanceTimersByTime(29_999);
    host.beginCapture(channel);
    vi.advanceTimersByTime(30_000);
    expect(child.messages.at(-1)).toEqual({ type: 'flush', channel: other });
    expect(fork).toHaveBeenCalledTimes(1);
  });

  it('waits for the last utterance, then releases and ignores retired process events', () => {
    host.prepareCloud(cloud);
    host.beginCapture('me');
    child.ready();
    host.endCapture('me');
    child.emit('message', { type: 'status', state: 'transcribing', queuedSegments: 0 });
    vi.advanceTimersByTime(30_000);
    expect(child.messages.at(-1)?.type).toBe('flush');
    child.emit('message', { type: 'status', state: 'listening', queuedSegments: 0 });
    vi.advanceTimersByTime(30_000);
    expect(child.messages.at(-1)?.type).toBe('shutdown');
    expect(host.lastReady).toBeNull();
    expect(host.lastStatus).toMatchObject({ state: 'standby' });
    const old = child;
    host.beginCapture('me');
    old.ready();
    old.emit('exit', 0);
    expect(host.lastReady).toBeNull();
    child.ready();
    host.sendPcm(pcm(), 10, 'me');
    expect(child.messages.at(-1)).toMatchObject({ type: 'pcm', channel: 'me' });
    expect(fork).toHaveBeenCalledTimes(2);
  });

  it('keeps a prewarmed local engine after both inputs stop', () => {
    host.start({ ...cloud(), backend: 'local', cloud: undefined });
    host.beginCapture('me');
    host.endCapture('me');
    vi.advanceTimersByTime(90_000);
    expect(child.messages.map(m => m.type)).toEqual(['init', 'flush']);
  });
});
