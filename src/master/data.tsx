import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useState,
} from 'react'
import {
  master,
  type MasterKind,
  type MasterRecord,
  type MasterWrite,
} from '../native/master'

export type RecordOf<K extends MasterKind> = Extract<MasterRecord, { kind: K }>
type MasterContext = {
  version: number
  write: typeof master.write
  refresh: () => void
}
const Data = createContext<MasterContext>({
  version: 0,
  write: master.write,
  refresh: () => {},
})

export function MasterProvider({ children }: { children: ReactNode }) {
  const [version, setVersion] = useState(0)
  const refresh = useCallback(() => setVersion((value) => value + 1), [])
  const write = useCallback(
    async (input: MasterWrite) => {
      const result = await master.write(input)
      refresh()
      return result
    },
    [refresh],
  )
  return (
    <Data.Provider value={{ version, write, refresh }}>
      {children}
    </Data.Provider>
  )
}

export function useMasterWrite() {
  return useContext(Data).write
}

export function useDataRefresh() {
  return useContext(Data).refresh
}

export function useQuery<T>(load: () => Promise<T>) {
  const { version } = useContext(Data)
  const [result, setResult] = useState<{
    load: typeof load
    data?: T
    error?: string
  }>()
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    let current = true
    void load().then(
      (data) => {
        if (current) setResult({ load, data })
      },
      (error: unknown) => {
        if (current) setResult({ load, error: errorMessage(error) })
      },
    )
    return () => {
      current = false
    }
  }, [load, version, attempt])
  return {
    ...(result?.load === load ? result : {}),
    retry: () => setAttempt((value) => value + 1),
  }
}

export function useList<K extends MasterKind>(
  kind: K,
  parentId?: string,
  includeArchived = true,
) {
  const load = useCallback(async () => {
    const records = await master.list({ kind, parentId, includeArchived })
    return records.filter(
      (record): record is RecordOf<K> => record.kind === kind,
    )
  }, [kind, parentId, includeArchived])
  return useQuery(load)
}

export function useRecord(id: string) {
  return useQuery(useCallback(() => master.get(id), [id]))
}

export function recordLabel(record: MasterRecord) {
  return record.kind === 'article'
    ? `Article ${record.articleNumber}`
    : 'name' in record
      ? record.name
      : 'Details'
}

export function errorMessage(error: unknown) {
  if (error instanceof Error) return error.message
  if (
    typeof error === 'object' &&
    error !== null &&
    'message' in error &&
    typeof error.message === 'string'
  )
    return error.message
  if (typeof error === 'string') return error
  return 'The local operation could not be completed. Try again.'
}
