import { useParams } from '@solidjs/router'
import { createEffect, For, Show } from 'solid-js'
import events from 'virtual:events'
import type { Event, Figure } from '../event'
import { mechanism, moment, origin, place, size } from '../format'
import { Missing } from './missing'

/** The figures `bodywave run` writes, in reading order. */
const CAPTIONS: Record<string, string> = {
  'solution.svg': 'Moment tensor solution and station map',
  'waveforms.svg': 'Observed and synthetic waveforms',
  'slip.svg': 'Slip on the fault plane',
  'slip-waveforms.svg': 'Waveforms of the slip model',
}

function figures(e: Event): Figure[] {
  return Object.keys(CAPTIONS).flatMap((name) => e.figures.filter((f) => f.name === name))
}

/** Narrow screens scroll a wide figure rather than shrink its labels past
 * reading: it keeps at least half its drawn width, and at least 720 px. */
function minWidth(f: Figure): string {
  return `${Math.min(f.width, Math.max(720, Math.round(f.width / 2)))}px`
}

export function EventPage() {
  const params = useParams<{ name: string }>()
  const event = () => events.find((e) => e.name === params.name)
  createEffect(
    () => event()?.title,
    (title) => {
      document.title = title ? `${title} · bodywave` : 'Not found · bodywave'
    },
  )
  return (
    <Show when={event()} fallback={<Missing />}>
      {(e) => (
        <article>
          <h1>{e().title}</h1>
          <dl class="summary">
            <dt>Origin</dt>
            <dd>{origin(e())}</dd>
            <dt>Epicentre</dt>
            <dd>{place(e())}</dd>
            <dt>Depth</dt>
            <dd>{e().depth} km</dd>
            <dt>Magnitude</dt>
            <dd>Mw {e().magnitude.toFixed(2)}</dd>
            <dt>Moment</dt>
            <dd>{moment(e())}</dd>
            <dt>Strike/dip/rake</dt>
            <dd>{mechanism(e())}</dd>
            <dt>Variance</dt>
            <dd>{e().variance.toFixed(3)}</dd>
            <dt>Structure</dt>
            <dd>{e().structure}</dd>
          </dl>
          <For each={figures(e())}>
            {(f) => (
              <figure>
                <div class="scroll">
                  <img
                    src={`/events/${e().name}/${f.name}`}
                    width={f.width}
                    height={f.height}
                    style={{ 'min-width': minWidth(f) }}
                    alt={CAPTIONS[f.name]}
                  />
                </div>
                <figcaption>{CAPTIONS[f.name]}</figcaption>
              </figure>
            )}
          </For>
          <h2>Files</h2>
          <ul class="files">
            <For each={e().files}>
              {(f) => (
                <li>
                  <a href={`/events/${e().name}/${f.name}`} download>
                    {f.name}
                  </a>
                  <span>{size(f.bytes)}</span>
                </li>
              )}
            </For>
          </ul>
        </article>
      )}
    </Show>
  )
}
