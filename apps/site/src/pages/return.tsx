import { useLocation, useNavigate } from '@solidjs/router'
import { createEffect, createSignal, Show, untrack } from 'solid-js'
import { finishSignIn } from '../earthscope'
import { FindPage } from './find'

export function ReturnPage() {
  const location = useLocation()
  const navigate = useNavigate()
  const returning = () => 'state' in location.query
  const [lost, setLost] = createSignal(false)

  createEffect(
    () => undefined,
    () => {
      if (!untrack(returning)) return
      document.title = 'Signing in · bodywave'
      void finishSignIn(window.location.href).then(({ back, problem }) => {
        if (back) {
          navigate(`/run/${back.event}`, { replace: true, state: { text: back.text, problem } })
          return
        }
        setLost(true)
        document.title = 'The sign-in did not finish · bodywave'
        navigate('/run', { replace: true })
      })
    },
  )

  return (
    <Show when={returning() || lost()} fallback={<FindPage />}>
      <article>
        <Show
          when={lost()}
          fallback={
            <p class="notice" role="status">
              Signing in…
            </p>
          }
        >
          <h1>The sign-in did not finish</h1>
          <p>
            <a href="/">Find an earthquake</a>, then sign in again from its page.
          </p>
        </Show>
      </article>
    </Show>
  )
}
