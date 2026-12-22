// 検証済みの Pages フォルダーを非公開の yoibi-site に積み、公開リポジトリの Actions で配信する。
// 使い方: node tools/deploy-pages.mjs ./artifacts/pages-01
import { execFileSync } from 'node:child_process';
import { cpSync, lstatSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, resolve } from 'node:path';

const SITE = 'Gazelle221B/yoibi-site';
const GAME = 'Gazelle221B/yoibi';
if (process.argv.length !== 3) throw new Error('Usage: node tools/deploy-pages.mjs <pages-directory>');
const source = resolve(process.argv[2]);
for (const name of ['index.html', 'yoibi-sw.js', 'pkg/yoibi_bg.wasm']) {
  if (!lstatSync(join(source, name)).isFile()) throw new Error('Not a Pages build: ' + source);
}

const run = (cmd, args, opts = {}) => execFileSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], ...opts }).trim();
const work = mkdtempSync(join(tmpdir(), 'yoibi-site-'));
try {
  // 改行の自動変換を止め、配信物をバイト単位でそのまま積む。
  run('git', ['-c', 'core.autocrlf=false', 'clone', '--quiet', '--depth', '1', `https://github.com/${SITE}.git`, work]);
  const git = (...args) => run('git', ['-C', work, '-c', 'core.autocrlf=false', '-c', 'core.safecrlf=false', ...args]);
  for (const name of readdirSync(work)) if (name !== '.git') rmSync(join(work, name), { recursive: true, force: true });
  cpSync(source, work, { recursive: true });
  git('add', '-A');
  const game = run('git', ['-C', resolve(import.meta.dirname, '..'), 'rev-parse', '--short=12', 'HEAD']);
  if (git('status', '--porcelain')) {
    git('commit', '--quiet', '-m', `Pages: ${basename(source)} (yoibi ${game})`);
    git('push', '--quiet', 'origin', 'HEAD:main');
  } else {
    console.log('yoibi-site は既に同じ内容です。');
  }
  const sha = git('rev-parse', 'HEAD');
  console.log('yoibi-site ' + sha);

  const before = run('gh', ['run', 'list', '-R', GAME, '--workflow', 'pages.yml', '-L', '1', '--json', 'databaseId', '--jq', '.[0].databaseId // 0']);
  run('gh', ['workflow', 'run', 'pages.yml', '-R', GAME, '--ref', 'main', '-f', 'site=' + sha]);
  let id = before;
  for (let i = 0; i < 30 && id === before; i++) {
    await new Promise(done => setTimeout(done, 2000));
    id = run('gh', ['run', 'list', '-R', GAME, '--workflow', 'pages.yml', '-L', '1', '--json', 'databaseId', '--jq', '.[0].databaseId // 0']);
  }
  if (id === before) throw new Error('Pages のワークフローが始まりません');
  console.log(`https://github.com/${GAME}/actions/runs/${id}`);
  execFileSync('gh', ['run', 'watch', id, '-R', GAME, '--exit-status', '--interval', '5'], { stdio: 'inherit' });
} finally {
  rmSync(work, { recursive: true, force: true });
}
