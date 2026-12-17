/** No credentials or physical devices. Run after build, optionally with --exe <unpacked app>. */
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { setTimeout as wait } from 'node:timers/promises';
import { _electron } from 'playwright';
import { WebSocketServer } from 'ws';
import { isolatedEnvironment, SMOKE_PROFILE_PREFIX } from './smoke-verdict.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const exe = process.argv.indexOf('--exe');
const launch = exe < 0 ? { args: [root] } : { executablePath: resolve(process.argv[exe + 1]) };
const profile = mkdtempSync(join(tmpdir(), SMOKE_PROFILE_PREFIX + 'audio-'));
const env = isolatedEnvironment(process.env);
delete env.ELECTRON_RENDERER_URL;
writeFileSync(join(profile, 'settings.json'), JSON.stringify({
  version: 2, onboarding: { schemaVersion: 1, completed: true },
  asr: { backend: 'cloud' }, ui: { lang: 'en', hotkeyToggle: '', hotkeyShot: '', autoLaunch: false },
}), 'utf8');

async function until(check, label, timeout = 6000) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    if (await check()) return;
    await wait(50);
  }
  throw new Error('Timed out waiting for ' + label);
}

const server = new WebSocketServer({ host: '127.0.0.1', port: 0 });
const tasks = [];
server.on('connection', ws => {
  const task = { frames: 0, finishes: 0, closed: false };
  tasks.push(task);
  ws.on('close', () => { task.closed = true; });
  ws.on('message', (data, binary) => {
    if (binary) { task.frames++; return; }
    const { action, task_id } = JSON.parse(data.toString()).header;
    const reply = (event, payload) => ws.send(JSON.stringify({ header: { task_id, event }, payload }));
    if (action === 'run-task') reply('task-started');
    if (action === 'finish-task') {
      task.finishes++;
      reply('result-generated', { output: { sentence: {
        text: 'Synthetic final', begin_time: 0, end_time: 500, sentence_end: true,
      } } });
      reply('task-finished');
    }
  });
});

let app;
try {
  await once(server, 'listening');
  app = await _electron.launch({ ...launch, cwd: root, env: { ...env, MC_USERDATA: profile } });
  const page = await app.firstWindow();
  await page.waitForSelector('select.session-select');
  await page.evaluate(async port => {
    const tracks = [];
    const acquire = async channel => {
      const ctx = new AudioContext({ sampleRate: 16000 });
      const osc = ctx.createOscillator();
      const dest = ctx.createMediaStreamDestination();
      osc.connect(dest);
      osc.start();
      await ctx.resume();
      const [track] = dest.stream.getAudioTracks();
      tracks.push({ channel, ctx, track });
      return dest.stream;
    };
    const media = navigator.mediaDevices;
    Object.defineProperties(media, {
      getUserMedia: { value: () => acquire('me') },
      getDisplayMedia: { value: () => acquire('them') },
      enumerateDevices: { value: async () => [] },
    });
    window.testTracks = tracks;
    await window.mc.setSettings({ asr: { backend: 'cloud-realtime', realtime: {
      baseUrl: 'ws://127.0.0.1:' + port, model: 'fixture', apiKey: 'local-test-only',
    } } });
  }, server.address().port);
  const status = () => page.evaluate(async () => (await window.mc.asrReplay()).status?.state);
  const toggle = channel => page.evaluate(ch => {
    const controls = [...document.querySelectorAll('.titlebar-actions > button')];
    const button = ch === 'them' ? controls[0] : controls.find(b => b.textContent.includes('🎤'));
    if (!button || button.disabled) throw new Error('Missing or disabled control: ' + ch);
    button.click();
  }, channel);
  await until(async () => await status() === 'standby', 'cloud standby');
  assert.equal(tasks.length, 0);
  const start = async channel => {
    const index = tasks.length;
    await toggle(channel);
    await until(() => tasks[index]?.frames >= 5, channel + ' audio frames');
    return tasks[index];
  };
  const meeting = await start('them');
  const mic = await start('me');
  const before = meeting.frames;
  await page.evaluate(() => {
    const { track } = window.testTracks.find(t => t.channel === 'me');
    track.stop();
    track.dispatchEvent(new Event('ended'));
  });
  await until(() => mic.closed && mic.finishes === 1, 'disconnected mic finish-task');
  await until(() => meeting.frames > before + 3, 'uninterrupted meeting');
  assert.equal(meeting.finishes, 0);
  assert.equal(await status(), 'speech');
  assert.equal(tasks.length, 2, 'no automatic mic restart');
  assert.match(await page.locator('.statusbar [role=img]').getAttribute('aria-label'), /Microphone disconnected/);
  const mic2 = await start('me');
  const micBefore = mic2.frames;
  await toggle('them');
  await until(() => meeting.closed && meeting.finishes === 1, 'manual meeting stop');
  await until(() => mic2.frames > micBefore + 3, 'uninterrupted mic');
  await toggle('me');
  await until(() => mic2.closed && mic2.finishes === 1, 'manual mic stop');
  await until(async () => await status() === 'listening', 'both channels idle');
  await until(async () => (await page.locator('.bubble-text').allTextContents()).join('').includes('Synthetic final'), 'last sentence');
  assert.equal(server.clients.size, 0);
  console.log('AUDIO_OK track loss, peer continuity, restart, independent stops, final text', tasks);
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].hide());
  await until(async () => await status() === 'standby', 'idle release', 40_000);
  const awake = await start('me');
  await toggle('me');
  await until(() => awake.closed && awake.finishes === 1, 'wake and finish');
  await page.evaluate(async () => {
    for (const { ctx, track } of window.testTracks) {
      if (track.readyState !== 'ended') throw new Error('Leaked input track');
      await ctx.close();
    }
  });
  console.log('AUDIO_OK idle release, cold restart and track cleanup');
} finally {
  for (const socket of server.clients) socket.terminate();
  server.close();
  if (app) await app.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
