import { randomBytes } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'

const template = readFileSync(new URL('../.env.example', import.meta.url), 'utf8')
const config = template
  .replace(/^POSTGRES_PASSWORD=$/m, () => 'POSTGRES_PASSWORD=' + randomBytes(32).toString('hex'))
  .replace(/^APP_DB_PASSWORD=$/m, () => 'APP_DB_PASSWORD=' + randomBytes(32).toString('hex'))
  .replace(/^AI_ENCRYPTION_KEY=$/m, () => 'AI_ENCRYPTION_KEY=' + randomBytes(32).toString('base64'))

try {
  writeFileSync(new URL('../.env', import.meta.url), config, { flag: 'wx', mode: 0o600 })
  console.log('Created .env with fresh local secrets. Keep this file private and back up the encryption key securely.')
} catch (error) {
  if (error.code !== 'EEXIST') throw error
  console.log('Kept your existing .env unchanged.')
}
