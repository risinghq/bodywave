import { minWidth } from './format'

/** The height of the event's name at the top of every image the crate draws.
 * The page already has it as a heading, so the figure starts below it. */
const TITLE = 50

/** An SVG the crate drew, on the same surface as the site's own drawings. It
 * scrolls sideways when the screen is narrower than it can be read at. */
export function ImageFigure(props: {
  src: string
  width: number
  height: number
  title: string
  caption: string
}) {
  return (
    <figure class="drawing">
      <div class="surface">
        <div class="scroll" tabindex="0" role="group" aria-label={props.title}>
          <div class="crop" style={{ 'min-width': minWidth(props.width), 'max-width': `${props.width}px` }}>
            <img
              src={props.src}
              width={props.width}
              height={props.height}
              style={{ 'margin-block-start': `${(-100 * TITLE) / props.width}%` }}
              alt={props.title}
            />
          </div>
        </div>
      </div>
      <figcaption>{props.caption}</figcaption>
    </figure>
  )
}
