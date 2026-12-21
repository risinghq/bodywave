import { Show } from 'solid-js'

/** What each file of a run holds, for a reader who has not used the crate. */
const ABOUT: Record<string, string> = {
  'event.toml': 'The settings of the run',
  'structure.toml': 'The rock layers the waves travel through',
  'stations.xml': 'The stations and their instruments',
  'waveforms.mseed': 'The recorded ground motion',
  'solution.json': 'The subevents, the mechanism and the moment rate',
  'solution.xml': 'The solution as QuakeML',
  'solution.svg': 'The solution, drawn',
  'waveforms.json': 'Recorded and predicted waves of the subevents',
  'waveforms.svg': 'The same waves, drawn',
  'slip.json': 'The slip on each part of the fault',
  'slip.svg': 'The slip model, drawn',
  'slip-waveforms.json': 'Recorded and predicted waves of the slip model',
  'slip-waveforms.svg': 'The same waves, drawn',
  'sweep.csv': 'The same event solved with other rock layers',
}

/** One downloadable file, with its size when the site knows it. */
export function FileRow(props: { name: string; href: string; size?: string }) {
  return (
    <li>
      <div>
        <a href={props.href} download={props.name}>
          {props.name}
        </a>
        <Show when={ABOUT[props.name]}>{(about) => <p>{about()}</p>}</Show>
      </div>
      <Show when={props.size}>
        <span>{props.size}</span>
      </Show>
    </li>
  )
}
