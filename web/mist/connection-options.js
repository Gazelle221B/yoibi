// Identify the built-in relay from the active connection, never from the
// editable form or the game URL alone. Do not put the relay in invitations.
export function bundledRelay(url, host) {
  return url.protocol === 'ws:' && url.host === host &&
    ['127.0.0.1','localhost'].includes(url.hostname) && url.pathname === '/relay' &&
    !url.search && !url.hash;
}

export function inviteHint(local, copied) {
  const action = copied ? '招待をコピーしました。' : '選択されたリンクをコピーしてください。';
  return action + (local ? 'この PC 専用です。別のウィンドウで開いてください。' :
    '仲間だけに渡し、通信先は別に共有してください。');
}

export function missingCaptain(local) {
  return local ? '船長に届きません。付属の中継は同じ PC 内専用です。N で下船し、招待を確認してください' :
    '船長に届きません。N で下船し、招待と時計の設定を確認してください';
}

// Optional servers are supplied by the player for this connection only.
// Keep errors independent of the input so credentials cannot reach the HUD.
export function iceServersFromForm(addresses = '', username = '', credential = '') {
  if (typeof addresses !== 'string' || addresses.length > 4096) throw new TypeError('通信先の入力を確認してください');
  const urls = addresses.trim().split(/\s+/).filter(Boolean);
  if (urls.length > 8) throw new TypeError('通信先は8件まで指定できます');
  const servers = [];
  for (const url of urls) {
    const match = /^(stun|stuns|turn|turns):([a-z0-9.-]+|\[[0-9a-f:]+\])(?::([0-9]{1,5}))?(?:\?transport=(udp|tcp))?$/i.exec(url);
    if (!match || (match[3] && (+match[3] < 1 || +match[3] > 65535)) ||
        (match[1].toLowerCase().startsWith('stun') && match[4])) {
      throw new TypeError('STUN / TURN の通信先を確認してください');
    }
    const turn = match[1].toLowerCase().startsWith('turn');
    if (turn && (typeof username !== 'string' || !username.trim() || username.length > 512 ||
        typeof credential !== 'string' || !credential || credential.length > 2048)) {
      throw new TypeError('TURN の利用者名と有効な短期パスワードが必要です');
    }
    servers.push(turn ? {urls: [url], username, credential} : {urls: [url]});
  }
  return servers;
}

export function checkedIceServers(servers = []) {
  if (!Array.isArray(servers) || servers.length > 8) throw new TypeError('通信先の入力を確認してください');
  return servers.flatMap(s => {
    if (!s || !Array.isArray(s.urls) || s.urls.length !== 1) throw new TypeError('通信先の入力を確認してください');
    return iceServersFromForm(s.urls[0], s.username, s.credential);
  });
}
