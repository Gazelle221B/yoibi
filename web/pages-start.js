// Pages entry only. The packaged harbour already provides isolation and
// continues to start bridge.js directly, without installing a service worker.
const progress = document.getElementById('progress');
const retry = document.getElementById('retry');
const fallback = document.createElement('a');
fallback.className = 'download';
fallback.href = 'https://github.com/Gazelle221B/yoibi/releases/latest';
fallback.textContent = 'Windows 版と WebGPU 版を入手';
retry.after(fallback);
const root = new URL('./', import.meta.url);
const worker = new URL('yoibi-sw.js', root);
const flag = 'yoibiIsolationReload';
const style = document.createElement('link');
style.rel = 'stylesheet';
style.href = new URL('pages.css', root).href;
document.head.append(style);

const summary = document.querySelector('#radio summary');
const hint = document.querySelector('#relay + .hint');
if (summary) summary.textContent = '通信先を設定（乗船には wss 中継が必要です）';
if (hint) hint.textContent =
  '単独航海に設定は不要です。仲間と遊ぶには、全員から届く同じ wss 中継を指定してください。僚船はダウンロード版の WebGPU で呼べます。';

function explain(message) {
  progress.textContent = message;
  retry.hidden = false;
  retry.onclick = () => {
    history.replaceState(null, '');
    location.reload();
  };
}

async function control() {
  const sw = navigator.serviceWorker;
  const registration = await sw.register(worker, { scope:root.href, updateViaCache:'none' });
  if (registration.scope !== root.href) throw Error('Unexpected registration scope');
  // A hard refresh bypasses the controller even when this registration is
  // already active. The *next* navigation only needs a ready registration.
  const ready = registration.active ? registration : await sw.ready;
  if (ready.scope !== root.href || ready.active?.scriptURL !== worker.href) {
    throw Error('Unexpected isolation worker');
  }
}

async function start() {
  if (!navigator.gpu) {
    return explain('WebGPU が使えません。ハードウェア アクセラレーションを有効にして、最新版の Chrome または Edge で開いてください。');
  }
  if (window.crossOriginIsolated && typeof SharedArrayBuffer === 'function') {
    if (history.state?.[flag]) history.replaceState(null, '');
    await import('./bridge.js');
    return;
  }
  if (window.top !== window) {
    return explain('このゲームは新しいタブで直接開いてください。');
  }
  // Switching browsing context groups for COOP can clear history.state. If
  // our worker already handled a reload, another reload cannot help either.
  const controlledReload = navigator.serviceWorker?.controller?.scriptURL === worker.href &&
    performance.getEntriesByType('navigation')[0]?.type === 'reload';
  if (!navigator.serviceWorker || history.state?.[flag] || controlledReload) {
    return explain('並列処理の準備ができません。サイトデータと Service Worker を許可してから、もう一度お試しください。');
  }
  progress.textContent = '出航準備中です。自動で一度だけ読み込み直します。';
  let timer;
  try {
    await Promise.race([control(), new Promise((_,reject) => {
      timer = setTimeout(() => reject(Error('Activation timed out')), 30000);
    })]);
    // Store the one-shot guard on this history entry. Never write a token,
    // query parameter or the invitation fragment into persistent storage.
    history.replaceState({[flag]:true}, '');
    location.reload();
  } catch {
    explain('出航の準備ができません。通信状況とサイトデータの許可を確認してから、もう一度お試しください。');
  } finally {
    clearTimeout(timer);
  }
}

start().catch(() => explain('ゲームを読み込めませんでした。通信状況を確認してから、もう一度お試しください。'));
