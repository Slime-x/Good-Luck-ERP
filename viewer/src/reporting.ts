import {
  accountWindow,
  customers,
  sumBalances,
  suppliers,
  zeroBalance,
} from './accounts'
import { inPeriod, resolvePeriod, type Period } from './calendar'
import { inventory } from './inventory'
import type { SourceData } from './model'
import {
  effectiveSupplierAllocations,
  endedDispatches,
  groupBy,
  indexBy,
  needed,
  postingOrder,
  postings,
} from './postings'
import { requireValue } from './validation'

const all: Period = { mode: 'all' }
const sum = <T>(rows: readonly T[], field: (row: T) => bigint) =>
  rows.reduce((total, row) => total + field(row), 0n)

export function projectDataset(dataset: SourceData) {
  const r = dataset.records
  const p = postings(r)
  const customer = customers(r, p)
  const supplier = suppliers(r, p)
  const stock = inventory(r, p)
  const locations = indexBy(r.locations, (row) => row.id)
  const customerIdentity = indexBy(r.customers, (row) => row.id)
  const supplierIdentity = indexBy(r.suppliers, (row) => row.id)
  const branches = groupBy(r.customer_branches, (row) => row.customer_id)
  const dispatchLines = groupBy(r.dispatch_lines, (row) => row.revision)
  const cancellations = endedDispatches(r)
  const sales = r.dispatches
    .map((row) => {
      const lines = needed(dispatchLines, row.revision, 'Dispatch Lines')
      return {
        row,
        lines,
        posting: p.source(row.revision),
        effective: !cancellations.has(row.revision),
      }
    })
    .sort(postingOrder)

  const coverage = indexBy(
    r.wage_settlement_coverage,
    (row) => row.production_revision,
  )
  const productionLines = groupBy(r.production_lines, (row) => row.revision)
  const production = r.production_writes
    .filter((row) => p.current(row.revision) && row.total_pairs > 0n)
    .map((row) => {
      const paid = coverage.get(row.revision)
      const lines = needed(productionLines, row.revision, 'Production Lines')
      requireValue(
        sum(lines, (line) => line.pairs) === row.total_pairs,
        'invalid_record',
        'Production lines do not match the daily total.',
        'Production',
      )
      return {
        row,
        posting: p.source(row.revision),
        lines,
        settlement: paid ? p.source(paid.settlement_revision) : null,
      }
    })
    .sort(postingOrder)
  const wages = r.wage_payments
    .filter((row) => p.current(row.revision))
    .map((row) => ({ row, posting: p.source(row.revision) }))
    .sort(postingOrder)
  const materialLines = groupBy(
    r.material_transaction_lines,
    (row) => row.revision,
  )
  const supplierAllocations = groupBy(
    effectiveSupplierAllocations(r),
    (row) => row.revision,
  )
  const supplierTransactions = r.supplier_material_writes
    .filter((row) => p.current(row.revision))
    .map((row) => ({
      row,
      posting: p.source(row.revision),
      lines: materialLines.get(row.revision) ?? [],
      allocations: supplierAllocations.get(row.revision) ?? [],
    }))
    .sort(postingOrder)
  const materialStock = stock.materials.filter((row) => !row.archived)

  function report(period: Period = all) {
    const bounds = resolvePeriod(r.fiscal_policies, period)
    const selected = <T extends { posting: { dates: { ad: string } } }>(
      rows: readonly T[],
    ) => rows.filter((row) => inPeriod(row.posting.dates.ad, bounds))
    const customerRows = selected(customer.rows)
    const supplierRows = selected(supplier.rows)
    const appliedWages = selected(wages).filter(
      (item) => item.posting.action !== 'void',
    )
    const productionRows = selected(production)
    const customerBalances = r.customers.map((record) => {
      const { current, broughtForward, closing } = accountWindow(
        customer.byId.get(record.id) ?? [],
        bounds,
      )
      return {
        record,
        balance: { current, broughtForward, closing },
        collectionLocation: needed(
          locations,
          record.collection_location_id,
          'Customers',
        ),
      }
    })
    const supplierBalances = r.suppliers.map((record) => {
      const { current, broughtForward, closing } = accountWindow(
        supplier.byId.get(record.id) ?? [],
        bounds,
      )
      return { record, balance: { current, broughtForward, closing } }
    })
    function totals<
      T extends {
        balance: {
          current: typeof zeroBalance
          broughtForward: typeof zeroBalance
          closing: typeof zeroBalance
        }
      },
    >(rows: readonly T[]) {
      return rows.reduce(
        (acc, { balance }) => ({
          current: sumBalances(acc.current, balance.current),
          broughtForward: sumBalances(
            acc.broughtForward,
            balance.broughtForward,
          ),
          closing: sumBalances(acc.closing, balance.closing),
        }),
        {
          current: zeroBalance,
          broughtForward: zeroBalance,
          closing: zeroBalance,
        },
      )
    }
    const regions = ['east', 'west', 'others', 'notGiven'].map((region) => ({
      region,
      ...totals(
        customerBalances.filter(
          (row) => row.collectionLocation.region === region,
        ),
      ),
    }))
    const dispatchRevenue = sum(customerRows, (row) =>
      row.kind === 'dispatch' ? row.charged : 0n,
    )
    const returnedSellableEstimatedCost = sum(
      customerRows,
      (row) => row.recoveredCost,
    )
    const returnCredits = sum(customerRows, (row) => row.returnCredit)
    const netSales = dispatchRevenue - returnCredits
    const actualCash = sum(customerRows, (row) =>
      row.cash > 0n ? row.cash : 0n,
    )
    const cashRefunds = sum(customerRows, (row) =>
      row.cash < 0n ? -row.cash : 0n,
    )
    const knownRealised = sum(customerRows, (row) => row.knownRealisedChange)
    const departmentCash = (department: string) =>
      sum(appliedWages, ({ row }) =>
        row.department === department ? row.amount_paisa : 0n,
      )
    const packingCash = departmentCash('packing')
    const productionSummary = (department: string) => {
      const rows = productionRows.filter(
        ({ row }) => row.department === department,
      )
      return {
        totalPairs: sum(rows, ({ row }) => row.total_pairs),
        unpaidPairs: sum(rows, ({ row, settlement }) =>
          settlement ? 0n : row.total_pairs,
        ),
      }
    }
    return {
      bounds,
      totals: {
        customers: totals(customerBalances),
        suppliers: totals(supplierBalances),
        supplierPurchases: sum(supplierRows, (row) =>
          row.kind === 'purchase' ? row.amount : 0n,
        ),
        actualSupplierPayments: sum(supplierRows, (row) =>
          row.kind === 'payment' ? row.amount : 0n,
        ),
        dispatchRevenue,
        returnCredits,
        returnedSellableEstimatedCost,
        netSales,
        actualCash,
        cashRefunds,
        netActualCash: actualCash - cashRefunds,
        waived: sum(customerRows, (row) => row.waived),
        salesBasedMargin:
          netSales -
          sum(customerRows, (row) => row.cost) +
          returnedSellableEstimatedCost,
        knownRealised,
        unknownReturnCostPairs: sum(
          customerRows,
          (row) => row.unknownReturnCostPairs,
        ),
        unknownCash: sum(customerRows, (row) => row.unknownCash),
        unknownWaiver: sum(customerRows, (row) => row.unknownWaiver),
        shoeCash: departmentCash('shoe'),
        upperCash: departmentCash('upper'),
        packingCash,
        packingAdjustedRealised: knownRealised - packingCash,
        shoes: productionSummary('shoe'),
        uppers: productionSummary('upper'),
        negativeFinished: stock.finished.filter((row) => row.sellablePairs < 0n)
          .length,
        lowMaterials: materialStock.filter((row) => row.low).length,
        negativeMaterials: materialStock.filter((row) => row.negative).length,
      },
      customerBalances,
      supplierBalances,
      regions,
      customerRows,
      supplierRows,
      sales: selected(sales),
      production: productionRows,
      wages: selected(wages),
      supplierTransactions: selected(supplierTransactions),
      materialMovements: selected(stock.movements).filter(
        (row) =>
          row.kind === 'materialPurchase' ||
          row.kind === 'manualConsumption' ||
          row.quantity.material !== 0n ||
          stock.materialIds.has(row.targetId),
      ),
      finished: stock.finished,
      materials: materialStock,
    }
  }
  return {
    dataset,
    report,
    customerLedger(
      id: string,
      period: Period | { readonly mode: 'toCurrent' } = all,
    ) {
      const record = needed(customerIdentity, id, 'Customers')
      const toCurrent = period.mode === 'toCurrent'
      return {
        record,
        branches: branches.get(id) ?? [],
        ...accountWindow(
          customer.byId.get(id) ?? [],
          toCurrent ? {} : resolvePeriod(r.fiscal_policies, period),
          toCurrent,
        ),
      }
    },
    supplierLedger(id: string, period: Period = all) {
      const record = needed(supplierIdentity, id, 'Suppliers')
      return {
        record,
        ...accountWindow(
          supplier.byId.get(id) ?? [],
          resolvePeriod(r.fiscal_policies, period),
        ),
      }
    },
    inventoryHistory(id: string, period: Period = all) {
      return stock.history(id, resolvePeriod(r.fiscal_policies, period))
    },
  }
}

export type Projection = ReturnType<typeof projectDataset>
export type ReportTotals = ReturnType<Projection['report']>['totals']
