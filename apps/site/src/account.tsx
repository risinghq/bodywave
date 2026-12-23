import { Show } from 'solid-js'
import styles from './account.module.css'
import { type Problem, signedIn } from './earthscope'

const PROBLEMS: Record<Problem, string> = {
  ended: 'Your EarthScope sign-in has ended, so this run is not signed in.',
  unreachable: 'EarthScope’s sign-in did not answer, so this run is not signed in.',
  unfinished: 'The sign-in did not finish.',
  unopened: 'EarthScope’s sign-in did not open. Check your connection and try again.',
  kept: 'Signing out did not work. Check your connection and try again.',
}

export function Account(props: { problem?: Problem; signIn: () => void; signOut: () => void }) {
  return (
    <>
      <div role="status">
        <Show when={props.problem}>{(p) => <p class={['notice', styles.problem]}>{PROBLEMS[p()]}</p>}</Show>
      </div>
      <div class={[styles.account, 'hint']}>
        <Show
          when={signedIn()}
          fallback={
            <>
              <span>An EarthScope account raises your daily download limit from 1 GiB to 1 TiB.</span>
              <button type="button" class="link" onClick={() => props.signIn()}>
                Sign in with EarthScope
              </button>
            </>
          }
        >
          <span>Signed in with EarthScope.</span>
          <button type="button" class="link" onClick={() => props.signOut()}>
            Sign out
          </button>
        </Show>
      </div>
    </>
  )
}
