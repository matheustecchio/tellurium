import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, describe, it } from 'node:test'
import { fileURLToPath } from 'node:url'

const script = fileURLToPath(new URL('../scripts/verify-release.ps1', import.meta.url))
const name = 'Tellurium_0.1.0_x64-setup.exe'
// PowerShell 7 module paths inherited from a parent shell break Windows PowerShell modules.
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => key.toLowerCase() !== 'psmodulepath'))
const flags = ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass']
const quote = value => `'${value.replaceAll("'", "''")}'`
const powershell = command => execFileSync('powershell.exe', [...flags, '-Command', command], { env, encoding: 'utf8' }).trim()
const digest = file => createHash('sha256').update(readFileSync(file)).digest('hex')

describe('release verification', { skip: process.platform !== 'win32' }, () => {
  let work, signed, unsigned, thumbprint, count = 0

  const place = (source, fileName = name) => {
    const directory = join(work, String(++count))
    mkdirSync(directory)
    const file = join(directory, fileName)
    copyFileSync(source, file)
    return file
  }
  const record = (file, changes = {}) => ({
    file: name,
    version: '0.1.0',
    sourceRevision: 'a'.repeat(40),
    buildRun: 'offline-test',
    sha256: digest(file),
    signerThumbprint: thumbprint,
    ...changes,
  })
  const write = (content) => {
    const file = join(work, `record-${++count}.json`)
    writeFileSync(file, typeof content === 'string' ? content : JSON.stringify(content))
    return file
  }
  const verify = (installer, recordFile) => spawnSync('powershell.exe',
    [...flags, '-File', script, '-Installer', installer, '-Record', recordFile], { env, encoding: 'utf8' })
  // Shadows the cmdlet to produce signature states that cannot be created without a signing key.
  const verifyWithSignature = (changes) => {
    const file = place(signed)
    const command = `function global:Get-AuthenticodeSignature { param($LiteralPath)
      $real = Microsoft.PowerShell.Security\\Get-AuthenticodeSignature -LiteralPath $LiteralPath
      $fake = [pscustomobject]@{ Status = $real.Status; SignatureType = $real.SignatureType
        SignerCertificate = $real.SignerCertificate; TimeStamperCertificate = $real.TimeStamperCertificate }
      ${changes}
      $fake }
    & ${quote(script)} -Installer ${quote(file)} -Record ${quote(write(record(file)))}`
    return spawnSync('powershell.exe', [...flags, '-Command', command], { env, encoding: 'utf8' })
  }
  const rejects = (result, reason) => {
    assert.notEqual(result.status, 0, `accepted: ${result.stdout}`)
    // Windows PowerShell wraps error text at the console width.
    assert.match(result.stderr.replace(/\r?\n/g, ''), reason)
    assert.doesNotMatch(result.stdout, /Verified/)
  }
  const accepts = (result) => {
    assert.equal(result.status, 0, result.stderr)
    assert.match(result.stdout, /Verified/)
  }

  before(() => {
    work = mkdtempSync(join(tmpdir(), 'tellurium-release-'))
    const windows = process.env.SystemRoot
    const programs = process.env['ProgramFiles(x86)']
    // Positive case: an embedded, timestamped Microsoft signature already on this machine.
    const source = [join(windows, 'System32', 'MRT.exe'), join(programs, 'Microsoft', 'Edge', 'Application', 'msedge.exe')]
      .find(existsSync)
    assert.ok(source, 'No embedded Microsoft-signed executable was found.')
    signed = join(work, 'signed.exe')
    copyFileSync(source, signed)
    thumbprint = powershell(`(Get-AuthenticodeSignature -LiteralPath ${quote(signed)}).SignerCertificate.Thumbprint`)
    unsigned = join(work, 'unsigned.exe')
    powershell(`Add-Type -TypeDefinition 'public class Fixture { public static void Main() {} }' -OutputType ConsoleApplication -OutputAssembly ${quote(unsigned)}`)
  })
  after(() => rmSync(work, { recursive: true, force: true }))

  it('accepts a matching record and leaves the file unchanged', () => {
    const file = place(signed)
    const approved = record(file)
    accepts(verify(file, write(approved)))
    accepts(verify(file, write({ ...approved, sha256: approved.sha256.toUpperCase(), signerThumbprint: thumbprint.toLowerCase() })))
    assert.equal(digest(file), approved.sha256)
  })

  it('rejects a modified copy against the reviewed digest', () => {
    const file = place(signed)
    const approved = write(record(file))
    appendFileSync(file, 'x')
    rejects(verify(file, approved), /SHA256 digest does not match/)
  })

  it('rejects a modified copy even when the record carries its digest', () => {
    const file = place(signed)
    const bytes = readFileSync(file)
    bytes[0x1000] ^= 1
    writeFileSync(file, bytes)
    rejects(verify(file, write(record(file))), /not trusted/)
  })

  it('rejects an unsigned file', () => {
    const file = place(unsigned)
    rejects(verify(file, write(record(file))), /no signature/)
  })

  it('rejects an unapproved signer', () => {
    const file = place(signed)
    rejects(verify(file, write(record(file, { signerThumbprint: '0'.repeat(40) }))), /signer is not approved/)
  })

  it('rejects a catalog signature that would not travel with a download', () => {
    const file = place(join(process.env.SystemRoot, 'System32', 'notepad.exe'))
    rejects(verify(file, write(record(file))), /not embedded/)
  })

  it('rejects an installer whose name differs from the record', () => {
    const file = place(signed, 'other-setup.exe')
    rejects(verify(file, write(record(file))), /name does not match/)
  })

  it('rejects a missing installer, record or readable record', () => {
    const file = place(signed)
    const approved = write(record(file))
    rejects(verify(join(work, 'absent.exe'), approved), /Installer is missing/)
    rejects(verify(file, join(work, 'absent.json')), /record is missing/)
    rejects(verify(file, write('{ not json')), /record is not valid/)
    rejects(verify(file, write('[]')), /record is not valid/)
    rejects(verify(file, write('')), /record is not valid/)
  })

  it('rejects every missing, blank or malformed field', () => {
    const file = place(signed)
    const approved = record(file)
    for (const field of Object.keys(approved)) {
      const partial = { ...approved }
      delete partial[field]
      for (const content of [partial, { ...approved, [field]: '' }, { ...approved, [field]: [approved[field]] }]) {
        rejects(verify(file, write(content)), new RegExp(`field '${field}'`))
      }
    }
    for (const field of ['sha256', 'signerThumbprint', 'sourceRevision']) {
      rejects(verify(file, write({ ...approved, [field]: 'REPLACE_ME' })), new RegExp(`field '${field}'`))
    }
  })

  it('accepts the unchanged signature through the test seam', () => {
    accepts(verifyWithSignature(''))
  })

  it('rejects an untrusted signature', () => {
    for (const status of ['NotTrusted', 'UnknownError', 'HashMismatch']) {
      rejects(verifyWithSignature(`$fake.Status = '${status}'`), /not trusted/)
    }
  })

  it('rejects a missing timestamp', () => {
    rejects(verifyWithSignature('$fake.TimeStamperCertificate = $null'), /no timestamp/)
  })

  it('rejects a timestamp certificate that is not trusted for timestamping', () => {
    rejects(verifyWithSignature('$fake.TimeStamperCertificate = $fake.SignerCertificate'), /timestamp is not trusted/)
  })
})
