import { randomBytes } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'

const template = readFileSync(new URL('../.env.example', import.meta.url), 'utf8')
const config = template
  .replace(/^POSTGRES_PASSWORD=$/m, () => 'POSTGRES_PASSWORD=' + randomBytes(32).toString('hex'))
  .replace(/^APP_DB_PASSWORD=$/m, () => 'APP_DB_PASSWORD=' + randomBytes(32).toString('hex'))

try {
  writeFileSync(new URL('../.env', import.meta.url), config, { flag: 'wx', mode: 0o600 })
  console.log('Created .env with fresh local secrets. Keep this file private.')
} catch (error) {
  if (error.code !== 'EEXIST') throw error
  console.log('Kept your existing .env unchanged.')
}
