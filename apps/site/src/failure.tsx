import { Show } from 'solid-js'
import type { Explained } from './errors'

export function Failure(props: { error: Explained; again: () => void; signIn?: () => void }) {
  return (
    <div class="error" role="alert">
      <p>{props.error.message}</p>
      <Show when={props.signIn && props.error.signIn}>
        {(label) => (
          <button type="button" onClick={() => props.signIn!()}>
            {label()}
          </button>
        )}
      </Show>
      <Show when={props.error.retry}>
        <button type="button" onClick={() => props.again()}>
          Try again
        </button>
      </Show>
      <Show when={props.error.message !== props.error.detail}>
        <details>
          <summary>Details</summary>
          <p>{props.error.detail}</p>
        </details>
      </Show>
    </div>
  )
}
