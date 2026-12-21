import type { CustomerReport, ReportSnapshot } from '../../native/reporting'
import type { ReportCalendar } from '../period'
import type { ReportTable } from '../tables'

type StatementLine = {
  date: string
  reference: string
  activity: string
  charge: string
  receipt: string
  credit: string
  refund: string
  waiver: string
  advanceApplied: string
  due: string
  advance: string
}

export type CustomerStatement = {
  kind: 'customerStatement'
  customerName: string
  collectionLocation: string
  period: string
  openingDue: string
  openingAdvance: string
  closingDue: string
  closingAdvance: string
  lines: StatementLine[]
}

export type InternalReport = {
  kind: 'internal'
  title: string
  period: string
  notes: string[]
  columns: string[]
  rows: string[][]
}

export type Printable = CustomerStatement | InternalReport

const statementActivity = {
  opening: 'Opening due',
  dispatch: 'Dispatch',
  payment: 'Receipt',
  settlement: 'Settlement',
  return: 'Return',
  refund: 'Cash refund',
} as const

export function periodText(
  snapshot: Pick<ReportSnapshot<unknown>, 'fromDates' | 'throughDates'>,
  calendar: ReportCalendar,
) {
  if (!snapshot.fromDates && !snapshot.throughDates)
    return 'All dates (' + calendar.toUpperCase() + ')'
  return [
    snapshot.fromDates?.[calendar] ?? 'First activity',
    'to',
    snapshot.throughDates?.[calendar] ?? 'Latest activity',
    calendar.toUpperCase(),
  ].join(' ')
}

export function customerStatement(
  snapshot: ReportSnapshot<CustomerReport>,
  calendar: ReportCalendar,
): CustomerStatement {
  const { customer, ledger, balances } = snapshot.data
  const lines: StatementLine[] = []
  for (const item of ledger.rows) {
    if (
      item.kind === 'dispatchCorrection' ||
      item.kind === 'receiptCorrection' ||
      item.kind === 'returnVoid'
    )
      continue
    lines.push({
      date: item.dates[calendar],
      reference: item.reference,
      activity: statementActivity[item.kind],
      charge: item.charged,
      receipt: item.cashReceived,
      credit: item.returnCredit,
      refund: item.cashRefunded,
      waiver: item.waived,
      advanceApplied: item.advanceApplied,
      due: item.balance.outstanding,
      advance: item.balance.advance,
    })
  }
  return {
    kind: 'customerStatement',
    customerName: customer.name,
    collectionLocation: customer.collectionLocation.name,
    period: periodText(snapshot, calendar),
    openingDue: balances.broughtForward.outstanding,
    openingAdvance: balances.broughtForward.advance,
    closingDue: balances.closing.outstanding,
    closingAdvance: balances.closing.advance,
    lines,
  }
}

export function internalReport(
  title: string,
  period: string,
  data: ReportTable,
  notes: string[] = [],
): InternalReport {
  return {
    kind: 'internal',
    title,
    period,
    notes,
    columns: [...data.columns],
    rows: data.rows.map((row) => [...row.cells]),
  }
}

export function printContent(report: Printable) {
  if (report.kind === 'internal')
    return {
      title: report.title,
      details: [report.period, ...report.notes],
      columns: report.columns,
      rows: report.rows,
    }
  return {
    title: 'Customer account statement',
    details: [
      report.customerName + ' - ' + report.collectionLocation,
      report.period,
      'Opening: NPR ' +
        report.openingDue +
        ' due / NPR ' +
        report.openingAdvance +
        ' advance',
      'Closing: NPR ' +
        report.closingDue +
        ' due / NPR ' +
        report.closingAdvance +
        ' advance',
      'Amounts in NPR',
    ],
    columns: [
      'Date',
      'Reference',
      'Activity',
      'Charge',
      'Receipt',
      'Credit',
      'Refund',
      'Waiver',
      'Advance used',
      'Due',
      'Advance',
    ],
    rows: report.lines.map((line) => [
      line.date,
      line.reference,
      line.activity,
      line.charge,
      line.receipt,
      line.credit,
      line.refund,
      line.waiver,
      line.advanceApplied,
      line.due,
      line.advance,
    ]),
  }
}
