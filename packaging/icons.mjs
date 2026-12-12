// Aus dem Vigil-Signet die Paketsymbole und die kleinen Statusbilder erzeugen.
// Auf dem Linux-Baurechner nach npm ci mit node packaging/icons.mjs ausführen.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const output = join(root, 'src-tauri/icons')
const source = join(root, 'packaging/icon.svg')
const svg = readFileSync(source, 'utf8')
const tmp = mkdtempSync(join(tmpdir(), 'vigil-icons-'))
const cli = join(root, 'node_modules/.bin/tauri')
function render(file, ...args) {
  execFileSync(cli, ['icon', file, '-o', tmp, ...args], { cwd: root, stdio: ['ignore', 'ignore', 'pipe'] })
}

// Größerer, kräftigerer Ring für die kleinen Flächen in der Taskleiste.
function frame(name, { colour, core = 15, angle = -51, progress, pause } = {}) {
  const ring = `cx="64" cy="64" r="40" fill="none" stroke-width="12"`
  const ink = colour ?? 'url(#arc)'
  let shape = `<circle ${ring} stroke="${ink}" stroke-dasharray="197 55" stroke-linecap="round" transform="rotate(${angle} 64 64)"/>`
  if (progress !== undefined) {
    const length = 2 * Math.PI * 40 * progress
    shape = `<circle ${ring} stroke="#536975"/>`
    if (length > 0) shape += `<circle ${ring} stroke="url(#arc)" stroke-dasharray="${length} 252" stroke-linecap="round" transform="rotate(-90 64 64)"/>`
  }
  const center = pause
    ? '<path stroke="#ffcd69" stroke-linecap="round" stroke-width="9" d="M55 51v26 M73 51v26"/>'
    : `<circle cx="64" cy="64" r="${core}" fill="${colour ?? 'url(#iris)'}"/>`
  const result = svg.replace(/<circle id="ring".*\/>/, shape).replace(/<circle id="core".*\/>/, center)
    .replace('fill="url(#halo)"', colour ? `fill="${colour}" opacity=".13"` : 'fill="url(#halo)"')
  const file = join(tmp, 'frame.svg')
  writeFileSync(file, result)
  render(file, '-p', '64')
  copyFileSync(join(tmp, '64x64.png'), join(output, 'tray', name + '.png'))
}

try {
  render(source)
  render(source, '-p', '1024')
  for (const name of ['32x32.png', '64x64.png', '128x128.png', '128x128@2x.png', 'icon.png', 'icon.ico', 'icon.icns']) {
    copyFileSync(join(tmp, name), join(output, name))
  }
  copyFileSync(join(tmp, '1024x1024.png'), join(root, 'packaging/icon-1024.png'))
  frame('safe')
  frame('pulse', { core: 20 })
  frame('setup', { colour: '#a5b8c5', core: 11 })
  frame('warn', { colour: '#ffca54' })
  frame('threat', { colour: '#ff625d', core: 18 })
  frame('paused', { colour: '#ffcd69', pause: true })
  for (let i = 0; i < 24; i++) frame('scan-' + String(i).padStart(2, '0'), { angle: -51 + 15 * i })
  for (let i = 0; i <= 20; i++) {
    const name = 'prog-' + String(i).padStart(2, '0')
    frame(name + '-a', { progress: i / 20, core: 12 })
    frame(name + '-b', { progress: i / 20, core: 19 })
  }
} finally {
  rmSync(tmp, { recursive: true, force: true })
}
