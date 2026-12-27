import { useState } from 'react'
import { Button } from '../components/ui/button'
import { useList } from '../master/data'
import { Heading, Load, Message } from '../master/ui'
import { type TabId } from '../workspace/record-tabs'
import { DispatchEditor } from './editor'
import { DispatchHistory } from './history'

export function DispatchWorkspace({ onOpen }: { onOpen: (id: TabId) => void }) {
  const customers = useList('customer', undefined, false)
  const articles = useList('article')
  const colours = useList('colour')
  const [editing, setEditing] = useState<'new' | 'historical'>()
  const [notice, setNotice] = useState('')
  const ready = !!customers.data?.length && !!colours.data?.length

  return (
    <div className="space-y-4">
      <Heading title="Dispatches">
        <Button
          variant="primary"
          disabled={!ready}
          onClick={() => setEditing('new')}
        >
          New dispatch
        </Button>
        <Button
          variant="outline"
          disabled={!ready}
          onClick={() => setEditing('historical')}
        >
          Record historical dispatch
        </Button>
      </Heading>
      {notice && (
        <p role="status" className="text-sm">
          {notice}
        </p>
      )}
      <Load queries={[customers, articles, colours]}>
        {() =>
          !ready && (
            <Message>
              Register a customer and an article colour to record a dispatch.
            </Message>
          )
        }
      </Load>
      <DispatchHistory onOpen={onOpen} />
      {editing && (
        <DispatchEditor
          customers={customers.data ?? []}
          articles={articles.data ?? []}
          colours={colours.data ?? []}
          historicalEntry={editing === 'historical'}
          onDismiss={() => setEditing(undefined)}
          onPosted={(posted) =>
            setNotice(`Dispatch posted · ${posted.reference}`)
          }
        />
      )}
    </div>
  )
}
