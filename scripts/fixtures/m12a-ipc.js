const invoke = (command, args = {}) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')

function check(condition, message) {
  if (!condition) throw new Error(message)
}

async function create(data) {
  return invoke('write_master', {
    input: {
      requestId: crypto.randomUUID(),
      change: { operation: 'create', data },
    },
  })
}

try {
  const location = await create({
    kind: 'location',
    name: 'Synthetic recovery location',
    region: 'west',
  })
  const customer = await create({
    kind: 'customer',
    name: '=Synthetic recovery customer',
    pan: '000000012',
    collectionLocationId: location.id,
  })
  const opening = await invoke('write_opening_inventory', {
    input: {
      requestId: crypto.randomUUID(),
      businessDate: '2026-07-18',
      allowBackdate: true,
      change: {
        operation: 'open',
        lines: [{ kind: 'customer', customerId: customer.id, amount: '20.01' }],
      },
    },
  })

  // Wait for the automatic post-commit job before exercising manual queueing.
  let state
  for (let attempt = 0; attempt < 150; attempt += 1) {
    state = await invoke('artifact_export_status')
    if (
      state.export.phase === 'ready' &&
      state.export.lastSuccess?.metadata.dataRevision === opening.revision
    ) {
      break
    }
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  const workbook = state?.export.lastSuccess
  check(
    workbook?.exportFormatVersion === 3 &&
      workbook.metadata.schemaVersion === 22 &&
      workbook.metadata.dataRevision === opening.revision &&
      workbook.metadata.origin.databaseId === state.current.origin.databaseId &&
      workbook.metadata.origin.restoreGeneration === 0 &&
      Number.isFinite(Date.parse(workbook.metadata.generatedAtUtc)),
    'Background workbook status differs',
  )
  await invoke('queue_artifact_export')

  const manifest = await invoke('create_recovery_backup')
  const verified = await invoke('verify_recovery_backup', {
    backupId: manifest.backupId,
  })
  const status = await invoke('artifact_backup_status')
  check(
    manifest.backupFormatVersion === 2 &&
      manifest.metadata.dataRevision === opening.revision &&
      manifest.files.length === 2 &&
      manifest.files[0].name === 'database.sqlite3' &&
      /^[a-f0-9]{64}$/.test(manifest.files[0].sha256) &&
      manifest.files[0].sizeBytes > 0 &&
      verified.backupId === manifest.backupId &&
      status.lastVerified.backupId === manifest.backupId &&
      status.running === false,
    'Recovery backup contract differs',
  )
  const transfer = await invoke('create_database_snapshot')
  check(transfer.dataRevision === opening.revision, 'Snapshot revision differs')

  try {
    await invoke('verify_recovery_backup', { backupId: '../database' })
    throw new Error('Path input was accepted')
  } catch (error) {
    check(!(error instanceof Error), 'Malformed backup ID was accepted')
  }
  try {
    await invoke('restore_recovery_backup', { backupId: manifest.backupId })
    throw new Error('Restore activation was accepted')
  } catch (error) {
    check(!(error instanceof Error), 'Restore activation was exposed')
  }
  await invoke('configure_artifact_export', {
    settings: {
      directory: document.body.dataset.exportFolder,
      debounceMs: 125,
    },
  })
  await invoke('queue_artifact_export')
  for (let attempt = 0; attempt < 150; attempt += 1) {
    state = await invoke('artifact_export_status')
    if (
      state.export.phase === 'ready' &&
      state.directory === document.body.dataset.exportFolder &&
      state.export.lastSuccess?.metadata.dataRevision === opening.revision
    ) {
      break
    }
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  check(
    state.export.phase === 'ready' && state.settings.debounceMs === 125,
    'Selected export did not finish',
  )
  if (document.body.dataset.externalFolder) {
    await invoke('save_recovery_theme', { theme: 'dark' })
    await invoke('configure_recovery_backups', {
      intervalHours: 12,
      retainAutomatic: 2,
      external: document.body.dataset.externalFolder,
    })
    let backup
    for (let attempt = 0; attempt < 180; attempt += 1) {
      backup = await invoke('recovery_workspace')
      if (backup.status.lastExternal?.backupId === manifest.backupId) break
      await new Promise((resolve) => setTimeout(resolve, 100))
    }
    check(
      backup?.status.lastExternal?.backupId === manifest.backupId &&
        backup.policy.intervalHours === 12 &&
        backup.policy.retainAutomatic === 2,
      'External recovery copy did not finish',
    )
  }
  if (document.body.dataset.restore) {
    await create({
      kind: 'location',
      name: 'After synthetic backup',
      region: 'east',
    })
    const selection = {
      type: 'recovery',
      backupId: manifest.backupId,
      location: 'local',
    }
    const first = await invoke('prepare_recovery_restore', { selection })
    check(
      first.backupDataRevision === '3' &&
        first.safetyBackup.metadata.dataRevision === '4',
      'Restore preview differs',
    )
    await create({
      kind: 'location',
      name: 'After restore review',
      region: 'east',
    })
    const stale = await invoke('confirm_recovery_restore', {
      token: first.token,
      confirmation: 'RESTORE',
    }).catch((error) => error)
    check(stale.code === 'staleRevision', 'Restore accepted a stale review')
    const ready = await invoke('prepare_recovery_restore', { selection })
    const rejected = await invoke('confirm_recovery_restore', {
      token: ready.token,
      confirmation: 'WRONG',
    }).catch((error) => error)
    check(
      rejected.code === 'invalidInput',
      'Restore accepted incorrect confirmation',
    )
    const restored = await invoke('confirm_recovery_restore', {
      token: ready.token,
      confirmation: 'RESTORE',
    })
    check(restored.restoredDataRevision === '3', 'Restored revision differs')
    for (let attempt = 0; attempt < 150; attempt += 1) {
      state = await invoke('artifact_export_status')
      if (
        state.export.phase === 'ready' &&
        state.export.lastSuccess?.metadata.origin.restoreGeneration === 1
      )
        break
      await new Promise((resolve) => setTimeout(resolve, 100))
    }
    check(
      state.export.lastSuccess?.metadata.origin.restoreGeneration === 1 &&
        state.export.lastSuccess.metadata.dataRevision === '3',
      'Restored generation did not publish',
    )
  }
  result.textContent = 'M12 artifact IPC checks passed'
} catch (error) {
  result.textContent = 'M12 artifact IPC check failed'
  document.body.append(
    Object.assign(document.createElement('pre'), {
      textContent: error.message ?? String(error),
    }),
  )
}
