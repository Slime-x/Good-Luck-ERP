import { syntheticArticlePhoto } from './m03a-ipc'

const ipc = window.__TAURI_INTERNALS__.invoke
const status = () => ipc('database_status')

function check(condition, label) {
  if (!condition) throw new Error(label)
}

export async function waitForArtifact(load, ready, label) {
  const deadline = performance.now() + 35000
  let artifact
  while (performance.now() < deadline) {
    artifact = await load()
    if (ready(artifact)) return artifact
    await new Promise((resolve) => setTimeout(resolve, 50))
  }
  throw new Error(label + ' timed out at ' + JSON.stringify(artifact))
}

export async function exportAt(revision, generation) {
  return waitForArtifact(
    () => ipc('artifact_export_status'),
    (state) =>
      state.export.phase === 'ready' &&
      state.export.lastSuccess?.metadata.dataRevision === revision &&
      state.export.lastSuccess?.metadata.origin.restoreGeneration ===
        generation,
    'Workbook publication',
  )
}

export async function reviewArtifacts(post, { alpha, stock, clearance }) {
  for (const data of [
    { kind: 'phone', customerId: alpha, phone: '0000012345' },
    {
      kind: 'customerPrice',
      customerId: alpha,
      articleId: stock.articleId,
      sellingPrice: '95.00',
    },
  ]) {
    await ipc('write_master', {
      input: {
        requestId: crypto.randomUUID(),
        change: { operation: 'create', data },
      },
    })
  }
  const draft = {
    eventId: clearance.eventId,
    reason: 'Synthetic workbook correction history',
    metadata: {
      method: 'Synthetic bank transfer',
      notes: '@M12E corrected note',
    },
  }
  const correction = await ipc('preview_receipt_metadata_correction', {
    input: draft,
  })
  const corrected = await ipc('write_receipt_metadata_correction', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: correction.dataRevision,
      expectedReceiptRevision: correction.receipt.revision,
      confirmed: true,
      draft,
    },
  })
  check(
    corrected.eventId === clearance.eventId,
    'Correction changed the receipt identity',
  )

  await ipc('configure_artifact_export', {
    settings: { directory: null, debounceMs: 2500 },
  })
  await exportAt((await status()).dataRevision, 0)
  const before = await ipc('artifact_export_status')
  for (const [index, prefix] of [...'=+-@'].entries()) {
    await ipc('write_master', {
      input: {
        requestId: crypto.randomUUID(),
        change: {
          operation: 'create',
          data: {
            kind: 'article',
            articleNumber: prefix + 'M12E literal',
            sizeRange: '39-43',
            productionCost: '90071992547409.93',
            sellingPrice: '0.01',
          },
          ...(index === 0 ? { photo: syntheticArticlePhoto } : {}),
        },
      },
    })
  }
  const revision = (await status()).dataRevision
  const exported = await exportAt(revision, 0)
  check(
    exported.export.attempts === before.export.attempts + 1,
    'The four commits must share one export attempt',
  )
  await ipc('save_recovery_theme', { theme: 'light' })
  await ipc('configure_recovery_backups', {
    intervalHours: 24,
    retainAutomatic: 14,
    external: document.body.dataset.externalFolder,
  })
  const snapshot = await ipc('create_database_snapshot')
  const backup = await ipc('create_recovery_backup')
  check(snapshot.dataRevision === revision, 'WAL transfer revision mismatch')
  check(
    backup.metadata.dataRevision === revision,
    'Local backup revision mismatch',
  )
  await waitForArtifact(
    () => ipc('artifact_backup_status'),
    (state) => state.lastExternal?.backupId === backup.backupId,
    'External recovery copy',
  )
  // The runner opens the live WAL and both SQLite artifacts while this window is active.
  document.body.append(
    Object.assign(document.createElement('p'), {
      textContent: 'M12 synthetic baseline ready at revision ' + revision,
    }),
  )
  return { backupId: backup.backupId, revision, post }
}

export async function restoreArtifacts({ backupId, revision, post }) {
  const pay = () =>
    post(
      'write_wage',
      {
        businessDate: '2026-08-21',
        change: {
          operation: 'payment',
          department: 'packing',
          payment: {
            amount: '12.34',
            paymentType: 'ordinary',
            notes: '@M12E after backup',
          },
        },
      },
      { confirmed: true },
    )
  const activate = async (location) => {
    const plan = await ipc('prepare_recovery_restore', {
      selection: { type: 'recovery', backupId, location },
    })
    check(plan.theme === 'light', 'Saved theme did not verify')
    check(plan.backupDataRevision === revision, 'Staged revision mismatch')
    const restored = await ipc('confirm_recovery_restore', {
      token: plan.token,
      confirmation: 'RESTORE',
    })
    check(
      restored.restoredDataRevision === revision,
      'Live restore revision mismatch',
    )
  }
  const first = await pay()
  const second = await pay()
  await activate('external')
  const next = await pay()
  const number = (posting) => Number(posting.reference.split('/')[1])
  check(
    number(next) === number(second) + 1 && number(next) > number(first),
    'A discarded reference was reused',
  )
  await activate('local')
  await exportAt(revision, 2)
  document.body.append(
    Object.assign(document.createElement('p'), {
      textContent:
        'Fiscal reference ' +
        second.reference +
        ' was followed by ' +
        next.reference,
    }),
  )
}
