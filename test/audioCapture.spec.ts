import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MicCapture } from '../src/audio/micCapture';
import { LoopbackCapture } from '../src/audio/loopbackCapture';

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => { resolve = r; });
  return { promise, resolve };
}
class FakeTrack extends EventTarget {
  readyState: MediaStreamTrackState = 'live';
  stop = vi.fn(() => { this.readyState = 'ended'; });
  end() {
    this.readyState = 'ended';
    this.dispatchEvent(new Event('ended'));
  }
}
let tracks: FakeTrack[];
let stream: MediaStream;
let acquire: ReturnType<typeof vi.fn>;
let addModule: ReturnType<typeof vi.fn>;
let close: ReturnType<typeof vi.fn>;
let resume: ReturnType<typeof vi.fn>;
beforeEach(() => {
  tracks = [new FakeTrack()];
  stream = { getTracks: () => tracks, getAudioTracks: () => tracks, getVideoTracks: () => [] } as unknown as MediaStream;
  acquire = vi.fn().mockResolvedValue(stream);
  addModule = vi.fn().mockResolvedValue(undefined);
  close = vi.fn().mockResolvedValue(undefined);
  resume = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal('navigator', { mediaDevices: { getUserMedia: acquire, getDisplayMedia: acquire } });
  vi.stubGlobal('AudioContext', class {
    state = 'suspended'; audioWorklet = { addModule }; close = close; resume = resume;
    destination = {}; createMediaStreamSource = () => ({ connect: vi.fn() });
    createGain = () => ({ gain: { value: 1 }, connect: vi.fn() });
  });
  vi.stubGlobal('AudioWorkletNode', class { port = { close: vi.fn() }; connect = vi.fn(); disconnect = vi.fn(); });
});
afterEach(() => vi.unstubAllGlobals());
for (const kind of ['mic', 'loopback'] as const) {
  describe(`${kind} transactional audio capture`, () => {
    const make = () => {
      const onEnded = vi.fn();
      const onActive = vi.fn();
      const cap = kind === 'mic' ? new MicCapture(onEnded, onActive) : new LoopbackCapture(onEnded, onActive);
      const start = () => cap instanceof MicCapture ? cap.start(undefined, vi.fn()) : cap.start(vi.fn());
      return { cap, start, onEnded, onActive };
    };
    it('notifies once per committed transition, before asynchronous audio cleanup', async () => {
      const { cap, start, onActive } = make();
      addModule.mockRejectedValueOnce(new Error('broken worklet'));
      await expect(start()).rejects.toThrow('broken worklet');
      expect(onActive).not.toHaveBeenCalled();
      tracks = [new FakeTrack()];
      await Promise.all([start(), start()]);
      const cleanup = deferred<void>();
      close.mockReturnValueOnce(cleanup.promise);
      const stopping = cap.stop();
      expect(onActive.mock.calls).toEqual([[true], [false]]);
      tracks = [new FakeTrack()];
      await start();
      cleanup.resolve();
      await stopping;
      tracks[0].end();
      await cap.stop();
      expect(onActive.mock.calls).toEqual([[true], [false], [true], [false]]);
    });
    it('coalesces double start, resumes suspended audio and releases on stop', async () => {
      const { cap, start } = make();
      await Promise.all([start(), start()]);
      expect(acquire).toHaveBeenCalledTimes(1);
      expect(resume).toHaveBeenCalledTimes(1);
      expect(cap.running).toBe(true);
      await cap.stop();
      expect(cap.running).toBe(false);
      expect(tracks[0].stop).toHaveBeenCalledTimes(1);
      expect(close).toHaveBeenCalledTimes(1);
    });
    it('cleans up failed setup and permits retry', async () => {
      const { cap, start } = make();
      addModule.mockRejectedValueOnce(new Error('worklet failed'));
      await expect(start()).rejects.toThrow('worklet failed');
      expect(cap.running).toBe(false);
      expect(tracks[0].stop).toHaveBeenCalledTimes(1);
      expect(close).toHaveBeenCalledTimes(1);
      tracks = [new FakeTrack()];
      await start();
      expect(cap.running).toBe(true);
      await cap.stop();
    });
    it('stop cancels an outstanding permission request without leaking its eventual stream', async () => {
      const { cap, start } = make();
      const permission = deferred<MediaStream>();
      acquire.mockReturnValueOnce(permission.promise);
      const pending = start();
      await cap.stop();
      permission.resolve(stream);
      await expect(pending).rejects.toThrow('cancelled');
      expect(cap.running).toBe(false);
      expect(tracks[0].stop).toHaveBeenCalledTimes(1);
      expect(addModule).not.toHaveBeenCalled();
    });
    it('cleans up on external end and restarts only on request', async () => {
      const { cap, start, onEnded } = make();
      await start();
      const old = tracks[0];
      old.dispatchEvent(new Event('mute'));
      expect(cap.running).toBe(true);
      expect(onEnded).not.toHaveBeenCalled();
      old.end();
      expect(cap.running).toBe(false);
      expect(onEnded).toHaveBeenCalledTimes(1);
      expect(close).toHaveBeenCalledTimes(1);
      expect(acquire).toHaveBeenCalledTimes(1);
      tracks = [new FakeTrack()];
      await start();
      old.end();
      expect(cap.running).toBe(true);
      expect(onEnded).toHaveBeenCalledTimes(1);
      expect(acquire).toHaveBeenCalledTimes(2);
      await cap.stop();
      tracks[0].end();
      expect(onEnded).toHaveBeenCalledTimes(1);
    });
    it('rejects a track that ends during asynchronous setup', async () => {
      const { cap, start, onEnded } = make();
      const loaded = deferred<void>();
      addModule.mockReturnValueOnce(loaded.promise);
      const pending = start();
      await Promise.resolve();
      expect(addModule).toHaveBeenCalledTimes(1);
      tracks[0].end();
      loaded.resolve();
      await expect(pending).rejects.toThrow('ended during setup');
      expect(cap.running).toBe(false);
      expect(close).toHaveBeenCalledTimes(1);
      expect(onEnded).not.toHaveBeenCalled();
    });
    it('rejects empty audio streams and releases all tracks', async () => {
      stream.getAudioTracks = () => [];
      const { cap, start } = make();
      await expect(start()).rejects.toThrow('no audio track');
      expect(cap.running).toBe(false);
      expect(tracks[0].stop).toHaveBeenCalledTimes(1);
    });
  });
}

it('does not stop a second capture when the first source ends', async () => {
  const meetingTrack = new FakeTrack();
  const micTrack = new FakeTrack();
  const makeStream = (track: FakeTrack) => ({
    getTracks: () => [track],
    getAudioTracks: () => [track],
    getVideoTracks: () => [],
  });
  acquire.mockResolvedValueOnce(makeStream(meetingTrack)).mockResolvedValueOnce(makeStream(micTrack));
  const meetingEnded = vi.fn();
  const micEnded = vi.fn();
  const meeting = new LoopbackCapture(meetingEnded);
  const mic = new MicCapture(micEnded);
  await meeting.start(vi.fn());
  await mic.start(undefined, vi.fn());
  meetingTrack.end();
  expect(meetingEnded).toHaveBeenCalledTimes(1);
  expect(meeting.running).toBe(false);
  expect(mic.running).toBe(true);
  expect(micEnded).not.toHaveBeenCalled();
  expect(micTrack.stop).not.toHaveBeenCalled();
  await mic.stop();
});
