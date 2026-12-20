import { mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// Resolve once. launch() redirects TEMP, so a later lookup would nest directories.
const root = tmpdir();
const chrome = process.env.CHROME_PATH ??
  join(process.env.ProgramFiles ?? 'C:/Program Files', 'Google/Chrome/Application/chrome.exe');

export async function launch() {
  const dir = await mkdtemp(join(root, 'yoibi-lab-'));
  for (const key of ['TMP', 'TEMP', 'TMPDIR', 'XDG_CACHE_HOME']) {
    process.env[key] = dir;
  }
  const { chromium } = await import('playwright-core');
  return chromium.launch({
    executablePath: chrome,
    headless: true, env: { ...process.env },
    args: [
      '--disable-gpu', '--disable-background-networking', '--disable-component-update',
      '--no-first-run', '--disable-sync', '--no-default-browser-check', '--disable-extensions',
      '--disable-breakpad', '--disable-crash-reporter', '--disable-default-apps',
      '--disable-background-timer-throttling', '--disable-renderer-backgrounding',
      '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1', '--no-proxy-server',
      '--force-webrtc-ip-handling-policy=default_public_interface_only', '--allow-loopback-in-peer-connection', '--disable-features=WebRtcHideLocalIpsWithMdns',
      '--disk-cache-dir=' + join(dir, 'cache'), '--crash-dumps-dir=' + join(dir, 'dumps')
    ]
  });
}
