import { Details, Load, Section } from '../master/ui'
import { npr } from '../opening/posting'
import { PeriodFilter } from '../production/period'
import { useCallback, useState } from 'react'
import { useQuery } from '../master/data'
import { wages, type WagePeriod } from '../native/wages'

export function useFinancialSummary(period: WagePeriod) {
  return useQuery(useCallback(() => wages.financialSummary(period), [period]))
}

export function FinancialOverview() {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [period, setPeriod] = useState<WagePeriod>({})
  const query = useFinancialSummary(period)
  return (
    <Section title="Financial summary">
      <PeriodFilter
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={setPeriod}
        label="Financial period"
      />
      <Load queries={[query]}>
        {() => {
          const summary = query.data!
          const realised = summary.realisedEstimatedGrossMargin
          return (
            <>
              <Details
                className="lg:grid-cols-3"
                entries={[
                  [
                    'Sales-based estimated gross margin',
                    npr(summary.salesBasedEstimatedGrossMargin),
                  ],
                  ['Realised estimated gross margin', npr(realised.known)],
                  [
                    'Estimated realised gross margin less actual packing payments',
                    npr(summary.realisedEstimatedGrossMarginLessPacking.known),
                  ],
                  ['Actual shoe wage payments', npr(summary.payments.shoe)],
                  ['Actual upper wage payments', npr(summary.payments.upper)],
                  [
                    'Actual packing wage payments',
                    npr(summary.payments.packing),
                  ],
                ]}
              />
              {summary.unknownReturnCostPairs !== '0' && (
                <p className="text-sm">
                  The sales-based estimate includes recorded cost recovery.
                  Historical return cost is unknown for{' '}
                  {summary.unknownReturnCostPairs} returned pairs.
                </p>
              )}
              {(realised.unknownCash !== '0.00' ||
                realised.unknownWaiver !== '0.00') && (
                <p className="text-sm">
                  The realised estimates are incomplete. Historical cost is
                  unknown for {npr(realised.unknownCash)} in cash and{' '}
                  {npr(realised.unknownWaiver)} in waivers.
                </p>
              )}
            </>
          )
        }}
      </Load>
    </Section>
  )
}
