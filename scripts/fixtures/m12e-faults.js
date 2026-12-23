const ipc = window.__TAURI_INTERNALS__.invoke
const result = document.querySelector('#result')
const { phase, externalFolder } = document.body.dataset
const database = () => ipc('database_status')
const exportStatus = () => ipc('artifact_export_status')
const backupStatus = () => ipc('artifact_backup_status')

async function waitFor(read, select) {
  const deadline = performance.now() + 38000
  let current
  while (performance.now() < deadline) {
    current = await read()
    if (select(current)) return current
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  throw new Error('Artifact state did not arrive: ' + JSON.stringify(current))
}

async function commit() {
  await ipc('write_master', {
    input: {
      requestId: crypto.randomUUID(),
      change: {
        operation: 'create',
        data: {
          kind: 'location',
          name: 'M12 synthetic ' + phase,
          region: 'east',
        },
      },
    },
  })
  return (await database()).dataRevision
}

async function ready(revision) {
  return waitFor(
    exportStatus,
    ({ export: status }) =>
      status.phase === 'ready' &&
      status.lastSuccess?.metadata.dataRevision === revision,
  )
}

async function run() {
  if (phase === 'external-full') {
    await ipc('configure_recovery_backups', {
      intervalHours: 24,
      retainAutomatic: 14,
      external: externalFolder,
    })
    const local = await ipc('create_recovery_backup')
    await waitFor(
      backupStatus,
      (status) =>
        status.lastVerified?.backupId === local.backupId &&
        status.externalFailureCode &&
        !status.lastExternal,
    )
    result.textContent = 'M12 fault observed'
    await waitFor(
      backupStatus,
      (status) =>
        !status.externalFailureCode &&
        status.lastExternal?.backupId === local.backupId,
    )
  } else if (phase === 'restore-crash') {
    const { history } = await ipc('recovery_workspace')
    const backup = history.find(
      (item) => item.kind === 'manual' && item.metadata.dataRevision === '3',
    )
    const plan = await ipc('prepare_recovery_restore', {
      selection: {
        type: 'recovery',
        location: 'local',
        backupId: backup.backupId,
      },
    })
    result.textContent = 'M12 crash point ready'
    await new Promise((resolve) => setTimeout(resolve, 2500))
    await ipc('confirm_recovery_restore', {
      token: plan.token,
      confirmation: 'RESTORE',
    })
    throw new Error('The restore interruption did not fire')
  } else if (phase === 'export-crash') {
    await commit()
    result.textContent = 'M12 crash point ready'
    await new Promise((resolve) => setTimeout(resolve, 2500))
    await ipc('queue_artifact_export')
    return
  } else if (phase === 'reopen') {
    await ready((await database()).dataRevision)
  } else {
    const revision = await commit()
    const failed = await waitFor(
      exportStatus,
      ({ export: state }) =>
        state.phase === 'retryPending' &&
        (phase === 'export-full'
          ? state.failure === 'destination'
          : state.failure === 'replacement' &&
            state.alternate?.metadata.dataRevision === revision),
    )
    result.textContent = 'M12 fault observed'
    if (failed.export.alternate) {
      const line = document.createElement('p')
      line.textContent = 'Published alternate ' + failed.export.alternate.name
      document.body.append(line)
    }
    const readyState = await ready(revision)
    if (phase === 'export-locked') {
      await ipc('configure_artifact_export', {
        settings: { ...readyState.settings, debounceMs: 5000 },
      })
    }
  }
  result.textContent = 'M12 fault retry checks passed'
}
try {
  await run()
} catch (cause) {
  result.textContent = 'M12 fault IPC check failed'
  const line = document.createElement('p')
  line.textContent = cause.message ?? String(cause)
  document.body.append(line)
}
